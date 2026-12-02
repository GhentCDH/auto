<script setup lang="ts">
import { computed, inject } from 'vue';
import { imagePageKey, tagAnchor } from './imagePage';

/** A tag of an image: scrolls to its card when it is on this page, else opens the image. */
const props = defineProps<{ tagId: string; imageId?: string }>();

const page = inject(imagePageKey, null);
const onPage = computed(() => page?.tagIds.value.includes(props.tagId));
</script>

<template>
  <a
    v-if="onPage"
    :href="`#${tagAnchor(tagId)}`"
    class="font-mono link link-hover"
    @click.prevent="page?.scrollToTag(tagId)"
    ><slot
  /></a>
  <router-link
    v-else-if="imageId"
    :to="`/images/${imageId}`"
    class="font-mono link link-hover"
    ><slot
  /></router-link>
  <span v-else class="font-mono"><slot /></span>
</template>
