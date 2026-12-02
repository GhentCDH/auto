<script setup lang="ts">
import type { BuildDetail } from '@/types';
import BaseStatusBadge from './BaseStatusBadge.vue';
import BuildLink from './BuildLink.vue';
import TagLink from './TagLink.vue';
import { shortRef } from '@/utils/images';

/** The chain of a tag's build: the build, its base, the base's base, and so on. */
defineProps<{ imageName: string; tag: string; build: BuildDetail }>();
</script>

<template>
  <ul class="timeline timeline-vertical timeline-compact timeline-snap-icon">
    <li>
      <div class="timeline-middle">
        <span class="block w-3 h-3 rounded-full bg-primary"></span>
      </div>
      <div class="timeline-end mb-4 text-sm">
        <div class="font-mono font-semibold">
          {{ shortRef(imageName) }}:{{ tag }}
        </div>
        <div>
          build <BuildLink :image-name="imageName" :tag="tag" :build="build" />
        </div>
      </div>
      <hr v-if="build.lineage.length > 0" />
    </li>
    <li v-for="(step, i) in build.lineage" :key="step.tag_id">
      <hr />
      <div class="timeline-middle">
        <span
          class="block w-3 h-3 rounded-full"
          :class="
            step.status === 'behind' ? 'bg-warning' : 'bg-base-content/40'
          "
        ></span>
      </div>
      <div class="timeline-end mb-4 text-sm space-y-1">
        <div class="flex flex-wrap items-center gap-2 font-semibold">
          <TagLink :tag-id="step.tag_id" :image-id="step.image_id"
            >{{ shortRef(step.image_name) }}:{{ step.tag }}</TagLink
          >
          <BaseStatusBadge :status="step.status" :since="step.behind_since" />
        </div>
        <div v-if="step.used">
          used
          <BuildLink
            :image-name="step.image_name"
            :tag="step.tag"
            :build="step.used"
          />
        </div>
        <div v-else class="text-base-content/70">used build unknown</div>
        <div
          v-if="step.status === 'behind' && step.current"
          class="text-base-content/70"
        >
          tag now
          <BuildLink
            :image-name="step.image_name"
            :tag="step.tag"
            :build="step.current"
          />
        </div>
      </div>
      <hr v-if="i < build.lineage.length - 1" />
    </li>
  </ul>
</template>
