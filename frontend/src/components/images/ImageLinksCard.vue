<script setup lang="ts">
import { ref } from 'vue';
import { useRouter } from 'vue-router';
import { toast } from 'vue-sonner';
import { Plus, Edit, Link2Off } from 'lucide-vue-next';
import { applicationsApi, imagesApi, servicesApi } from '@/api';
import type { CreateImage, ImageRelation, LinkImage } from '@/types';
import Modal from '@/components/common/Modal.vue';
import ConfirmDialog from '@/components/common/ConfirmDialog.vue';
import EntitySelector from '@/components/common/EntitySelector.vue';
import ImageForm from './ImageForm.vue';
import LinkImageForm from './LinkImageForm.vue';
import { useAuth } from '@/composables/useAuth';
import { shortRef } from '@/utils/images';

const props = defineProps<{
  owner: 'applications' | 'services';
  ownerId: string;
  images: ImageRelation[];
}>();

const emit = defineEmits<{ changed: [] }>();

const router = useRouter();
const { canEdit } = useAuth();

type Step = 'select' | 'create' | 'form';
const showLink = ref(false);
const step = ref<Step>('select');
const selected = ref<{ id: string; name: string } | null>(null);
const initialName = ref('');
const editing = ref<ImageRelation | null>(null);
const unlinking = ref<ImageRelation | null>(null);

function link(imageId: string, data: LinkImage) {
  return props.owner === 'applications'
    ? applicationsApi.linkImage(props.ownerId, imageId, data)
    : servicesApi.linkImage(props.ownerId, imageId, data);
}

function unlink(imageId: string) {
  return props.owner === 'applications'
    ? applicationsApi.unlinkImage(props.ownerId, imageId)
    : servicesApi.unlinkImage(props.ownerId, imageId);
}

function message(e: unknown, fallback: string) {
  return e instanceof Error ? e.message : fallback;
}

function openLink() {
  step.value = 'select';
  selected.value = null;
  initialName.value = '';
  showLink.value = true;
}

function onSelect(entity: { id: string; name: string }) {
  selected.value = entity;
  step.value = 'form';
}

function onCreateRequest(term: string) {
  initialName.value = term;
  step.value = 'create';
}

async function onCreate(data: CreateImage) {
  try {
    const created = await imagesApi.create(data);
    selected.value = { id: created.id, name: created.name };
    step.value = 'form';
  } catch (e: unknown) {
    toast.error(message(e, 'Failed to create the image'));
  }
}

async function onLink(data: LinkImage) {
  if (!selected.value) return;
  try {
    await link(selected.value.id, data);
    showLink.value = false;
    toast.success('Image linked');
    emit('changed');
  } catch (e: unknown) {
    toast.error(message(e, 'Failed to link the image'));
  }
}

async function onEdit(data: LinkImage) {
  if (!editing.value) return;
  try {
    await link(editing.value.id, data);
    editing.value = null;
    toast.success('Image link updated');
    emit('changed');
  } catch (e: unknown) {
    toast.error(message(e, 'Failed to update the link'));
  }
}

async function onUnlink() {
  if (!unlinking.value) return;
  try {
    await unlink(unlinking.value.id);
    unlinking.value = null;
    toast.success('Image unlinked');
    emit('changed');
  } catch (e: unknown) {
    toast.error(message(e, 'Failed to unlink'));
  }
}
</script>

<template>
  <div class="card bg-base-200">
    <div class="card-body">
      <div class="flex justify-between items-center">
        <h2 class="card-title">Images</h2>
        <button v-if="canEdit" class="btn btn-sm btn-ghost" @click="openLink">
          <Plus class="w-4 h-4" /> Add
        </button>
      </div>
      <div v-if="images.length === 0" class="text-base-content/70">
        No images linked
      </div>
      <div v-else class="overflow-x-auto overflow-y-hidden">
        <table class="table table-sm">
          <thead>
            <tr>
              <th>Image</th>
              <th>Tag</th>
              <th class="w-full">Notes</th>
              <th class="w-20"></th>
            </tr>
          </thead>
          <tbody>
            <tr v-for="image in images" :key="image.id" class="align-middle">
              <td
                class="cursor-pointer hover:text-primary font-mono text-sm whitespace-nowrap"
                :title="image.name"
                @click="router.push(`/images/${image.id}`)"
              >
                {{ shortRef(image.name) }}
              </td>
              <td>
                <span
                  class="badge badge-outline badge-sm font-mono whitespace-nowrap"
                >
                  {{ image.tag }}
                </span>
              </td>
              <td>{{ image.relation_notes || '-' }}</td>
              <td class="flex justify-end">
                <template v-if="canEdit">
                  <button
                    class="btn btn-ghost btn-xs"
                    title="Edit link"
                    @click="editing = image"
                  >
                    <Edit class="w-4 h-4" />
                  </button>
                  <button
                    class="btn btn-ghost btn-xs text-error"
                    title="Unlink"
                    @click="unlinking = image"
                  >
                    <Link2Off class="w-4 h-4" />
                  </button>
                </template>
              </td>
            </tr>
          </tbody>
        </table>
      </div>
    </div>

    <Modal
      :title="step === 'create' ? 'Create Image' : 'Link Image'"
      :open="showLink"
      @close="showLink = false"
    >
      <EntitySelector
        v-if="step === 'select'"
        title="Images"
        :fetch-fn="imagesApi.list"
        :exclude-ids="images.map((i) => i.id)"
        :allow-create="true"
        @select="onSelect"
        @create="onCreateRequest"
        @cancel="showLink = false"
      />
      <ImageForm
        v-else-if="step === 'create'"
        :initial-name="initialName"
        @submit="onCreate"
        @cancel="step = 'select'"
      />
      <LinkImageForm
        v-else-if="selected"
        @submit="onLink"
        @cancel="showLink = false"
      />
    </Modal>

    <Modal
      title="Edit Image Link"
      :open="editing !== null"
      @close="editing = null"
    >
      <LinkImageForm
        v-if="editing"
        :initial="{ tag: editing.tag, notes: editing.relation_notes ?? '' }"
        @submit="onEdit"
        @cancel="editing = null"
      />
    </Modal>

    <ConfirmDialog
      :open="unlinking !== null"
      title="Unlink image"
      :message="`Unlink '${unlinking?.name}' from this ${owner === 'applications' ? 'application' : 'service'}?`"
      confirm-label="Unlink"
      danger
      @confirm="onUnlink"
      @cancel="unlinking = null"
    />
  </div>
</template>
