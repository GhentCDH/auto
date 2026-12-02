<script setup lang="ts">
import { computed } from 'vue';
import { formatDate } from '@/utils/dates';

const props = defineProps<{ status: string; since?: string | null }>();

const badgeClass = computed(() => {
  switch (props.status) {
    case 'current':
      return 'badge-soft badge-success';
    case 'behind':
      return 'badge-warning';
    default:
      return 'badge-ghost';
  }
});

const label = computed(() => {
  switch (props.status) {
    case 'current':
      return 'no newer base image';
    case 'behind':
      return props.since
        ? `newer base image since ${formatDate(props.since)}`
        : 'newer base image';
    case 'unknown':
      return 'base unknown';
    case 'pending':
      return 'base not polled yet';
    default:
      return props.status;
  }
});

// Only the base image is compared: distro packages can have newer versions in any case.
const title = computed(() => {
  switch (props.status) {
    case 'current':
      return 'The base tag points to the same build this image was built on. A rebuild without cache can still pick up package fixes, if the Dockerfile upgrades packages.';
    case 'behind':
      return 'The base tag has a newer build than the one this image was built on. A rebuild picks it up.';
    case 'unknown':
      return 'The build has no provenance, so its base is not known. Build it with the shared publish workflow.';
    case 'pending':
      return 'Auto has not polled the base tag yet, so it does not know if the base has a newer build. The next poll tells.';
    default:
      return undefined;
  }
});
</script>

<template>
  <span
    class="badge badge-sm whitespace-nowrap"
    :class="badgeClass"
    :title="title"
  >
    {{ label }}
  </span>
</template>
