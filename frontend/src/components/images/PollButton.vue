<script setup lang="ts">
import { RefreshCw } from 'lucide-vue-next';

/** "Poll now", with a spinner while a poll runs on the server. */
defineProps<{ polling: boolean }>();
defineEmits<{ click: [] }>();
</script>

<template>
  <button class="btn" :disabled="polling" @click="$emit('click')">
    <span v-if="polling" class="loading loading-spinner loading-sm"></span>
    <RefreshCw v-else class="w-4 h-4" />
    {{ polling ? 'Polling…' : 'Poll now' }}
  </button>
</template>
