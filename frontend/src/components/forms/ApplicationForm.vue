<script setup lang="ts">
import { ref, watch, onMounted } from 'vue';
import type {
  Application,
  CreateApplication,
  UpdateApplication,
} from '@/types';
import { environments, statuses } from '@/values';
import { requireConfig } from '@/composables/useConfig';

const props = defineProps<{
  application?: Application;
  duplicateApplication?: Application;
  initialName?: string;
}>();

const emit = defineEmits<{
  submit: [data: CreateApplication | UpdateApplication];
  cancel: [];
}>();

const appDefaults = requireConfig().defaults.application;
const form = ref<CreateApplication>({
  name: props.initialName || '',
  description: '',
  repository_url: '',
  environment: appDefaults.environment,
  url: '',
  status: appDefaults.status,
  outline_url: '',
});

watch(
  () => props.application,
  (app) => {
    if (app) {
      form.value = {
        name: app.name,
        description: app.description || '',
        repository_url: app.repository_url || '',
        environment: app.environment,
        url: app.url || '',
        status: app.status,
        outline_url: app.outline_url || '',
      };
    }
  },
  { immediate: true }
);

watch(
  () => props.duplicateApplication,
  (app) => {
    if (app) {
      form.value = {
        name: `${app.name} (copy)`,
        description: app.description || '',
        repository_url: app.repository_url || '',
        environment: app.environment,
        url: app.url || '',
        status: app.status,
        outline_url: app.outline_url || '',
      };
    }
  },
  { immediate: true }
);

function handleSubmit() {
  emit('submit', form.value);
}

const nameInput = ref<HTMLInputElement>();

onMounted(() => {
  nameInput.value?.focus();
});
</script>

<template>
  <form @submit.prevent="handleSubmit" class="space-y-4">
    <fieldset class="fieldset">
      <legend class="fieldset-legend">Name *</legend>
      <input
        v-model="form.name"
        ref="nameInput"
        type="text"
        class="input w-full"
        required
      />
    </fieldset>

    <fieldset class="fieldset">
      <legend class="fieldset-legend">Description</legend>
      <textarea v-model="form.description" class="textarea w-full" rows="3" />
      <div class="label">optional</div>
    </fieldset>

    <fieldset class="fieldset">
      <legend class="fieldset-legend">Repository URL</legend>
      <input
        v-model="form.repository_url"
        type="url"
        class="input w-full"
        placeholder="https://github.com/..."
      />
      <div class="label">optional</div>
    </fieldset>

    <fieldset class="fieldset">
      <legend class="fieldset-legend">URL</legend>
      <input
        v-model="form.url"
        type="url"
        class="input w-full"
        placeholder="https://..."
      />
      <div class="label">optional - main URL to access the application</div>
    </fieldset>

    <fieldset class="fieldset">
      <legend class="fieldset-legend">Outline Document URL</legend>
      <input
        v-model="form.outline_url"
        type="url"
        class="input w-full"
        placeholder="https://docs.example.com/doc/..."
      />
      <div class="label">
        optional - link to the Outline wiki page for this application
      </div>
    </fieldset>

    <fieldset class="fieldset">
      <legend class="fieldset-legend">Environment</legend>
      <select v-model="form.environment" class="select w-full">
        <option
          v-for="(label, value) in environments"
          :key="value"
          :value="value"
        >
          {{ label }}
        </option>
      </select>
    </fieldset>

    <fieldset class="fieldset">
      <legend class="fieldset-legend">Status</legend>
      <select v-model="form.status" class="select w-full">
        <option v-for="(label, value) in statuses" :key="value" :value="value">
          {{ label }}
        </option>
      </select>
    </fieldset>

    <div class="flex justify-end gap-2">
      <button type="button" class="btn" @click="emit('cancel')">Cancel</button>
      <button type="submit" class="btn btn-primary">
        {{ application ? 'Update' : 'Create' }}
      </button>
    </div>
  </form>
</template>
