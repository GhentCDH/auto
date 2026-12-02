<script setup lang="ts">
import { toast } from 'vue-sonner';
import { Copy } from 'lucide-vue-next';

const props = defineProps<{ command: string }>();

async function copy() {
  try {
    await navigator.clipboard.writeText(props.command);
    toast.success('Copied to clipboard');
  } catch {
    toast.error('Could not copy');
  }
}
</script>

<template>
  <div class="flex items-center gap-2">
    <code class="font-mono text-sm bg-base-300 rounded px-2 py-1 break-all">
      {{ command }}
    </code>
    <button
      type="button"
      class="btn btn-ghost btn-xs"
      title="Copy"
      @click="copy"
    >
      <Copy class="w-4 h-4" />
    </button>
  </div>
</template>
