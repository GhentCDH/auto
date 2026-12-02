<script setup lang="ts">
import type { ImageDependent } from '@/types';
import BaseStatusBadge from './BaseStatusBadge.vue';
import TagLink from './TagLink.vue';
import { shortRef } from '@/utils/images';

/** Image tags built on this image. */
defineProps<{
  dependents: ImageDependent[];
  /** Show which tag of this image each one is built on. */
  showBaseTag?: boolean;
}>();
</script>

<template>
  <ul class="space-y-1">
    <li
      v-for="d in dependents"
      :key="`${d.tag_id}-${d.base_tag_id}`"
      class="flex flex-wrap items-center gap-2"
    >
      <TagLink :tag-id="d.tag_id" :image-id="d.image_id"
        >{{ shortRef(d.image_name) }}:{{ d.tag }}</TagLink
      >
      <span v-if="showBaseTag" class="text-sm text-base-content/70">
        on <TagLink :tag-id="d.base_tag_id">{{ d.base_tag }}</TagLink>
      </span>
      <BaseStatusBadge
        v-if="d.status !== 'current'"
        :status="d.status"
        :since="d.behind_since"
      />
    </li>
  </ul>
</template>
