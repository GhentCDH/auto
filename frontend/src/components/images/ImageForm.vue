<script setup lang="ts">
import { ref } from 'vue';
import type { CreateImage, Image } from '@/types';

const props = defineProps<{ image?: Image; initialName?: string }>();

const emit = defineEmits<{
  submit: [data: CreateImage];
  cancel: [];
}>();

const form = ref<CreateImage>({
  name: props.image?.name ?? props.initialName ?? '',
  description: props.image?.description ?? '',
});

function handleSubmit() {
  emit('submit', form.value);
}
</script>

<template>
  <form @submit.prevent="handleSubmit" class="space-y-4">
    <fieldset class="fieldset">
      <legend class="fieldset-legend">Image</legend>
      <input
        v-model="form.name"
        class="input w-full font-mono"
        placeholder="ghcr.io/ghentcdh/my-app"
        :disabled="!!image"
        required
      />
      <div class="label">
        registry and repository without tag; php becomes docker.io/library/php
      </div>
    </fieldset>
    <fieldset class="fieldset">
      <legend class="fieldset-legend">Description</legend>
      <textarea v-model="form.description" class="textarea w-full" rows="2" />
    </fieldset>
    <div class="flex justify-end gap-2">
      <button type="button" class="btn" @click="emit('cancel')">Cancel</button>
      <button type="submit" class="btn btn-primary">
        {{ image ? 'Save' : 'Create' }}
      </button>
    </div>
  </form>
</template>
