<script setup lang="ts">
import { computed } from 'vue';
import type { BuildRef } from '@/types';
import { registryUrl, shortDigest } from '@/utils/images';
import { formatDate } from '@/utils/dates';

/** A build as `<short digest>, built <date>`; the digest links to the registry's page. */
const props = defineProps<{
  imageName: string;
  tag: string;
  build: BuildRef;
}>();

const url = computed(() =>
  registryUrl(props.imageName, props.tag, props.build)
);
</script>

<template>
  <span
    ><a
      v-if="url"
      :href="url"
      target="_blank"
      rel="noopener"
      class="font-mono link link-hover"
      :title="build.platform_digest ?? build.digest"
      >{{ shortDigest(build.digest) }}</a
    ><span v-else class="font-mono" :title="build.digest">{{
      shortDigest(build.digest)
    }}</span
    >, built {{ build.created ? formatDate(build.created) : '-' }}</span
  >
</template>
