<script setup lang="ts">
import { ref } from 'vue';
import type { LinkImage } from '@/types';

const props = defineProps<{ initial?: LinkImage }>();

const emit = defineEmits<{
  submit: [data: LinkImage];
  cancel: [];
}>();

const form = ref<LinkImage>({
  tag: props.initial?.tag ?? '',
  notes: props.initial?.notes ?? '',
});

function handleSubmit() {
  emit('submit', {
    tag: form.value.tag?.trim() || undefined,
    notes: form.value.notes,
  });
}
</script>

<template>
  <form @submit.prevent="handleSubmit" class="space-y-4">
    <fieldset class="fieldset">
      <legend class="fieldset-legend">Tag</legend>
      <input
        v-model="form.tag"
        class="input w-full font-mono"
        placeholder="latest"
      />
      <div class="label">
        the tag this application or service runs, e.g. 0.96
      </div>
    </fieldset>
    <fieldset class="fieldset">
      <legend class="fieldset-legend">Notes</legend>
      <textarea v-model="form.notes" class="textarea w-full" rows="3" />
      <div class="label">optional</div>
    </fieldset>
    <div class="flex justify-end gap-2">
      <button type="button" class="btn" @click="emit('cancel')">Cancel</button>
      <button type="submit" class="btn btn-primary">Save</button>
    </div>
  </form>
</template>
