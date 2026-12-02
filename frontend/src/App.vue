<script setup lang="ts">
import { ref, onMounted, computed } from 'vue';
import { useRoute } from 'vue-router';
import NavBar from './components/layout/NavBar.vue';
import { versionApi } from './api';
import { loadConfig } from './composables/useConfig';
import { useAuth } from './composables/useAuth';
import { Toaster } from 'vue-sonner';
import 'vue-sonner/style.css';
import { CircleCheckBig } from 'lucide-vue-next';

const version = ref<string | null>(null);
// Gate the app on config: form defaults and dropdown options come from the
// server, so views must not render until the config has loaded.
const configReady = ref(false);
const configFailed = ref(false);

// Show the app chrome when authenticated, or always in open mode (auth off).
const { isAuthenticated, authEnabled } = useAuth();

// Some routes (e.g. login) opt out of the centered `container` so they can
// span the full viewport width.
const route = useRoute();
const fullWidth = computed(() => route.meta.fullWidth === true);

onMounted(async () => {
  try {
    await loadConfig();
    configReady.value = true;
  } catch {
    configFailed.value = true;
  }

  try {
    const data = await versionApi.get();
    version.value = data.version;
  } catch {
    // Silently fail - version display is not critical
  }
});
</script>

<template>
  <Toaster
    position="bottom-left"
    :visibleToasts="5"
    :toastOptions="{
      unstyled: false,
      classes: {
        toast: 'rounded-box!',
        error: 'bg-error!',
        success: '',
        warning: 'bg-warning!',
        info: 'bg-base-200!',
      },
    }"
  >
    <template #success-icon>
      <CircleCheckBig class="text-success" :size="18" />
    </template>
  </Toaster>
  <div class="flex min-h-screen flex-col bg-base-100">
    <NavBar v-if="!authEnabled || isAuthenticated" />
    <main :class="['flex-1', { 'container mx-auto': !fullWidth }]">
      <!-- keyed on the path: detail pages load their entity once, so /images/a to
           /images/b must mount a new page; query changes (list filters) keep it -->
      <router-view v-if="configReady" :key="$route.path" />
      <div
        v-else-if="configFailed"
        class="flex h-64 items-center justify-center text-error"
      >
        Failed to load configuration. Is the backend reachable?
      </div>
      <div v-else class="flex h-64 items-center justify-center">
        <span class="loading loading-spinner loading-lg"></span>
      </div>
    </main>
    <footer class="py-4 text-center text-sm text-base-content/50 font-mono">
      <span v-if="version">v{{ version }}</span>
    </footer>
  </div>
</template>
