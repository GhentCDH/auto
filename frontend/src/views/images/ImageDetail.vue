<script setup lang="ts">
import { computed, provide, ref } from 'vue';
import { useRouter } from 'vue-router';
import { imagesApi } from '@/api';
import type { ImageWithRelations } from '@/types';
import EntityDetail from '@/components/common/EntityDetail.vue';
import EnvironmentBadge from '@/components/common/EnvironmentBadge.vue';
import CopyCommand from '@/components/images/CopyCommand.vue';
import DependentList from '@/components/images/DependentList.vue';
import ImageForm from '@/components/images/ImageForm.vue';
import PollButton from '@/components/images/PollButton.vue';
import TagCard from '@/components/images/TagCard.vue';
import { imagePageKey, tagAnchor } from '@/components/images/imagePage';
import { useAuth } from '@/composables/useAuth';
import { useImagePoll } from '@/composables/useImagePoll';
import { ownerPath } from '@/utils/images';

const router = useRouter();
const { canEdit } = useAuth();

const entityDetailRef = ref<InstanceType<typeof EntityDetail> | null>(null);
const image = computed(
  () => entityDetailRef.value?.entity as ImageWithRelations | null
);

const users = computed(() =>
  image.value
    ? [
        ...image.value.applications.map((u) => ({
          ...u,
          path: ownerPath('application', u.id),
        })),
        ...image.value.services.map((u) => ({
          ...u,
          path: ownerPath('service', u.id),
        })),
      ]
    : []
);

provide(imagePageKey, {
  tagIds: computed(() => image.value?.tags.map((t) => t.id) ?? []),
  scrollToTag: (tagId) =>
    document
      .getElementById(tagAnchor(tagId))
      ?.scrollIntoView({ behavior: 'smooth', block: 'start' }),
});

function dependentsOf(tagId: string) {
  return image.value?.dependents.filter((d) => d.base_tag_id === tagId) ?? [];
}

const { polling, pollImage } = useImagePoll(() =>
  entityDetailRef.value?.loadData(true)
);
</script>

<template>
  <div class="space-y-6">
    <EntityDetail
      ref="entityDetailRef"
      entity-name="Image"
      list-path="/images"
      list-label="Images"
      :fetch-fn="
        imagesApi.get as (id: string) => Promise<{ id: string; name: string }>
      "
      :update-fn="
        imagesApi.update as (id: string, data: unknown) => Promise<unknown>
      "
      :delete-fn="imagesApi.delete"
    >
      <template #details>
        <div v-if="image" class="space-y-3">
          <div v-if="image.description">{{ image.description }}</div>
          <div>
            <div class="text-sm text-base-content/70">Source repository</div>
            <a
              v-if="image.source_repo"
              :href="image.source_repo"
              target="_blank"
              class="link link-hover"
            >
              {{ image.source_repo }}
            </a>
            <span v-else>-</span>
          </div>
          <div v-if="image.rebuild_command">
            <div class="text-sm text-base-content/70 mb-1">
              Rebuild the latest release
            </div>
            <CopyCommand :command="image.rebuild_command" />
          </div>
          <div v-else class="alert alert-info text-sm">
            Not built with GhentCDH's shared publish workflow: no provenance (so
            the base may be unknown) and no rebuild command. Move the repository
            to that workflow.
          </div>
          <PollButton
            v-if="canEdit"
            class="btn-sm"
            :polling="polling"
            @click="pollImage(image.id)"
          />
        </div>
      </template>

      <template #relations>
        <template v-if="image">
          <h2 class="card-title">Used by applications and services</h2>
          <div v-if="users.length === 0" class="text-base-content/70">
            No application or service uses this image.
          </div>
          <ul v-else class="space-y-1">
            <li
              v-for="u in users"
              :key="u.path"
              class="cursor-pointer hover:text-primary flex items-center gap-2"
              @click="router.push(u.path)"
            >
              <EnvironmentBadge :environment="u.environment" />
              {{ u.name }}
              <span class="badge badge-outline badge-sm font-mono">{{
                u.tag
              }}</span>
            </li>
          </ul>

          <h2 class="card-title mt-6">Base image of</h2>
          <div
            v-if="image.dependents.length === 0"
            class="text-base-content/70"
          >
            No followed image is built on this image.
          </div>
          <DependentList v-else :dependents="image.dependents" show-base-tag />
        </template>
      </template>

      <template #form="{ onSubmit, onCancel }">
        <ImageForm
          v-if="image"
          :image="image"
          @submit="onSubmit"
          @cancel="onCancel"
        />
      </template>
    </EntityDetail>

    <template v-if="image">
      <TagCard
        v-for="tag in image.tags"
        :key="tag.id"
        :image-name="image.name"
        :tag="tag"
        :dependents="dependentsOf(tag.id)"
      />
    </template>
  </div>
</template>
