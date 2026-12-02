<script setup lang="ts">
import { computed } from 'vue';

/** A severity pill; the slot replaces the label (e.g. "exploited", or a count). */
const props = defineProps<{ severity: string }>();

// Solid pills with one hue per level, so each one reads in light and dark mode.
// DaisyUI has no orange: high mixes the theme's error and warning, so it follows the theme.
const badgeClass = computed(() => {
  switch (props.severity.toLowerCase()) {
    case 'critical':
      return 'badge-error';
    case 'high':
      return 'badge-high';
    case 'medium':
      return 'badge-warning';
    case 'low':
      return 'badge-info';
    default:
      return 'badge-neutral';
  }
});
</script>

<template>
  <span class="severity badge badge-sm whitespace-nowrap" :class="badgeClass">
    <slot>{{ severity }}</slot>
  </span>
</template>

<style scoped>
.badge-high {
  --badge-color: color-mix(
    in oklab,
    var(--color-error) 55%,
    var(--color-warning)
  );
  --badge-fg: var(--color-error-content);
  background-color: var(--badge-color);
  border-color: var(--badge-color);
  color: var(--badge-fg);
}

/* the light theme's content colours are dark; on these solid pills white reads better */
@media not (prefers-color-scheme: dark) {
  .severity.severity {
    --badge-fg: #fff;
    color: #fff;
  }
}
</style>
