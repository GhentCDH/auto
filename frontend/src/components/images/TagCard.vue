<script setup lang="ts">
import { computed } from 'vue';
import type { ImageDependent, TagDetail } from '@/types';
import BaseLineage from './BaseLineage.vue';
import BaseStatusBadge from './BaseStatusBadge.vue';
import BuildLink from './BuildLink.vue';
import BuildVulnerabilities from './BuildVulnerabilities.vue';
import DependentList from './DependentList.vue';
import TagLink from './TagLink.vue';
import { tagAnchor } from './imagePage';
import { shortRef } from '@/utils/images';
import { formatDate } from '@/utils/dates';

/** One followed tag of an image: its build, base, runtimes, scan and vulnerabilities. */
const props = defineProps<{
  imageName: string;
  tag: TagDetail;
  /** Image tags built on this tag. */
  dependents: ImageDependent[];
}>();

const build = computed(() => props.tag.build);
const base = computed(() => build.value?.lineage[0] ?? null);

function day(value: string | null) {
  return value ? formatDate(value) : '-';
}
</script>

<template>
  <div :id="tagAnchor(tag.id)" class="card bg-base-200 scroll-mt-4">
    <div class="card-body space-y-4">
      <div class="flex flex-wrap items-center gap-3">
        <h2 class="card-title font-mono">{{ tag.tag }}</h2>
        <span class="text-sm text-base-content/70"
          >checked {{ day(tag.checked_at) }}</span
        >
      </div>
      <div v-if="dependents.length > 0" class="text-sm">
        <div class="text-base-content/70 mb-1">Base image of</div>
        <DependentList :dependents="dependents" />
      </div>
      <div v-if="tag.error" class="alert alert-error text-sm">
        Poll failed: {{ tag.error }}
      </div>
      <div v-if="!build" class="text-base-content/70">Not polled yet.</div>
      <template v-else>
        <div class="grid grid-cols-1 md:grid-cols-4 gap-4 text-sm">
          <div>
            <div class="text-base-content/70">Build</div>
            <BuildLink :image-name="imageName" :tag="tag.tag" :build="build" />
          </div>
          <div>
            <div class="text-base-content/70">Base</div>
            <template v-if="base">
              <TagLink :tag-id="base.tag_id" :image-id="base.image_id"
                >{{ shortRef(base.image_name) }}:{{ base.tag }}</TagLink
              >
              <div v-if="base.used">
                on
                <BuildLink
                  :image-name="base.image_name"
                  :tag="base.tag"
                  :build="base.used"
                />
              </div>
            </template>
            <div v-else class="font-mono">unknown</div>
            <BaseStatusBadge
              :status="build.base_status"
              :since="build.behind_since"
            />
          </div>
          <div>
            <div class="text-base-content/70">Runtimes</div>
            {{ build.runtimes.join(', ') || '-' }}
          </div>
          <div>
            <div class="text-base-content/70">Scanned</div>
            {{ day(build.scanned_at) }}
            <div v-if="build.scan_error" class="text-error">
              {{ build.scan_error }}
            </div>
          </div>
        </div>
        <details v-if="build.lineage.length > 0" class="text-sm">
          <summary class="cursor-pointer font-semibold">
            Base chain ({{ build.lineage.length }})
          </summary>
          <BaseLineage
            class="mt-3"
            :image-name="imageName"
            :tag="tag.tag"
            :build="build"
          />
        </details>
        <BuildVulnerabilities :build="build" />
      </template>
    </div>
  </div>
</template>
