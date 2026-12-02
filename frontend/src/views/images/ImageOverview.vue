<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import { useRoute, useRouter } from 'vue-router';
import { toast } from 'vue-sonner';
import { Search } from 'lucide-vue-next';
import { imagesApi } from '@/api';
import type { CreateImage, ImageUsage } from '@/types';
import LoadingSpinner from '@/components/common/LoadingSpinner.vue';
import EmptyState from '@/components/common/EmptyState.vue';
import EnvironmentBadge from '@/components/common/EnvironmentBadge.vue';
import Modal from '@/components/common/Modal.vue';
import BaseStatusBadge from '@/components/images/BaseStatusBadge.vue';
import ImageForm from '@/components/images/ImageForm.vue';
import PollButton from '@/components/images/PollButton.vue';
import SeverityBadge from '@/components/images/SeverityBadge.vue';
import { useAuth } from '@/composables/useAuth';
import { useImagePoll } from '@/composables/useImagePoll';
import { ownerPath, shortRef } from '@/utils/images';

const route = useRoute();
const router = useRouter();
const { canEdit } = useAuth();

const rows = ref<ImageUsage[]>([]);
const loading = ref(true);
const error = ref('');
const showCreate = ref(false);
const search = ref('');

const fixableOnly = computed(() => route.query.fixable === 'true');
const kevOnly = computed(() => route.query.kev === 'true');
const withFixable = computed(
  () => rows.value.filter((r) => r.fixable > 0).length
);

const visibleRows = computed(() => {
  const q = search.value.trim().toLowerCase();
  if (!q) return rows.value;
  return rows.value.filter((row) =>
    [
      row.entity_name,
      row.image_name,
      row.tag,
      row.base ?? '',
      ...row.runtimes,
    ].some((text) => text.toLowerCase().includes(q))
  );
});

function setFilter(key: 'fixable' | 'kev', on: boolean) {
  const query = { ...route.query };
  if (on) query[key] = 'true';
  else delete query[key];
  router.replace({ query });
}

/** `silent`: keep the table on screen while it reloads (a background refresh). */
async function load(silent = false) {
  loading.value = !silent;
  error.value = '';
  try {
    rows.value = await imagesApi.overview({
      fixable: fixableOnly.value || undefined,
      kev: kevOnly.value || undefined,
    });
  } catch (e: unknown) {
    error.value = e instanceof Error ? e.message : 'Failed to load images';
  } finally {
    loading.value = false;
  }
}

watch(
  () => route.query,
  () => load(),
  { immediate: true }
);

const { polling, pollAll } = useImagePoll(() => load(true));

async function create(data: CreateImage) {
  try {
    const created = await imagesApi.create(data);
    showCreate.value = false;
    router.push(`/images/${created.id}`);
  } catch (e: unknown) {
    toast.error(e instanceof Error ? e.message : 'Failed to create the image');
  }
}
</script>

<template>
  <div class="p-6">
    <div
      class="flex flex-row justify-between items-start sm:items-center gap-4 mb-6"
    >
      <h1 class="text-2xl font-bold">Images</h1>
      <button v-if="canEdit" class="btn btn-primary" @click="showCreate = true">
        Add Image
      </button>
    </div>

    <div class="mb-6 flex justify-end w-full gap-2">
      <router-link to="/vulnerabilities" class="btn">
        <Search class="w-4 h-4" /> Look up a vulnerability
      </router-link>
      <PollButton v-if="canEdit" :polling="polling" @click="pollAll" />
    </div>

    <div class="mb-4 flex flex-wrap items-center gap-6">
      <form class="join" @submit.prevent>
        <input
          v-model="search"
          type="text"
          placeholder="Search images..."
          class="input input-bordered join-item w-64"
        />
      </form>
      <label class="label cursor-pointer gap-2">
        <input
          type="checkbox"
          class="toggle toggle-sm"
          :checked="fixableOnly"
          @change="
            setFilter('fixable', ($event.target as HTMLInputElement).checked)
          "
        />
        Has a fixable vulnerability
      </label>
      <label class="label cursor-pointer gap-2">
        <input
          type="checkbox"
          class="toggle toggle-sm"
          :checked="kevOnly"
          @change="
            setFilter('kev', ($event.target as HTMLInputElement).checked)
          "
        />
        Known exploited only
      </label>
      <span class="text-sm text-base-content/70 ml-auto">
        {{ rows.length }} in use, {{ withFixable }} with a fixable vulnerability
      </span>
    </div>

    <LoadingSpinner v-if="loading" />
    <div v-else-if="error" class="alert alert-error">{{ error }}</div>
    <EmptyState
      v-else-if="visibleRows.length === 0"
      message="No images found. Link an image on an application or service, with the tag it runs."
    />
    <div v-else class="overflow-x-auto">
      <table class="table">
        <thead>
          <tr>
            <th class="flex justify-start">
              <span class="badge badge-sm badge-neutral">env</span>
              <div class="ml-4">For</div>
            </th>
            <th>Image</th>
            <th>Base</th>
            <th>Runtime</th>
            <th
              class="text-right"
              title="Fixable vulnerabilities in distro packages and runtimes"
            >
              System
            </th>
            <th
              class="text-right"
              title="Fixable vulnerabilities in lockfile dependencies"
            >
              App
            </th>
            <th>Exploited</th>
          </tr>
        </thead>
        <tbody>
          <tr
            v-for="(row, index) in visibleRows"
            :key="`${row.entity_id}-${row.image_id}`"
            class="hover:bg-base-200 transition-colors duration-75 cursor-pointer"
            :class="index % 2 === 0 ? '' : 'bg-base-200/50'"
            @click="router.push(`/images/${row.image_id}`)"
          >
            <td class="font-medium">
              <div class="flex items-center gap-x-5 whitespace-nowrap">
                <EnvironmentBadge :environment="row.environment" />
                <router-link
                  :to="ownerPath(row.entity_type, row.entity_id)"
                  class="link link-hover"
                  @click.stop
                >
                  {{ row.entity_name }}
                </router-link>
              </div>
            </td>
            <td class="font-mono text-sm">
              <div class="whitespace-nowrap">
                {{ shortRef(row.image_name) }}:{{ row.tag }}
              </div>
              <span
                v-if="row.poll_error"
                class="badge badge-error badge-sm"
                :title="row.poll_error"
              >
                poll failed
              </span>
            </td>
            <td>
              <div class="flex items-center gap-2 whitespace-nowrap">
                <span class="font-mono text-sm">{{
                  row.base ? shortRef(row.base) : '-'
                }}</span>
                <BaseStatusBadge
                  :status="row.base_status"
                  :since="row.behind_since"
                />
              </div>
            </td>
            <td class="text-sm whitespace-nowrap">
              {{ row.runtimes.join(', ') || '-' }}
            </td>
            <td class="text-right font-mono">{{ row.fixable_system }}</td>
            <td class="text-right font-mono">{{ row.fixable_app }}</td>
            <td>
              <SeverityBadge
                v-if="row.kev > 0"
                severity="critical"
                title="Known exploited vulnerabilities"
                >{{ row.kev }}</SeverityBadge
              >
              <span v-else class="text-base-content/50">-</span>
            </td>
          </tr>
        </tbody>
      </table>
    </div>

    <Modal title="Create Image" :open="showCreate" @close="showCreate = false">
      <ImageForm
        v-if="showCreate"
        @submit="create"
        @cancel="showCreate = false"
      />
    </Modal>
  </div>
</template>
