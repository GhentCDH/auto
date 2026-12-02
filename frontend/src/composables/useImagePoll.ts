import { computed, onMounted, onUnmounted, ref } from 'vue';
import { toast } from 'vue-sonner';
import { imagesApi } from '@/api';
import type { PollStatus } from '@/types';

const BUSY_EVERY_MS = 3000;
const IDLE_EVERY_MS = 10000;

// One status for the whole app: every image page shows the same poll, whoever started it.
const status = ref<PollStatus | null>(null);
// The `finished` count the poll started in this tab waits past, and its toast.
const ownPoll = ref<{ after: number; toastId: string | number } | null>(null);
// The open image page (there is one at a time): reloaded after every finished poll.
let reload: (() => void) | null = null;
let timer: ReturnType<typeof setTimeout> | null = null;

function schedule() {
  if (timer) clearTimeout(timer);
  timer = null;
  // keep checking while an image page is open, or while this tab's toast waits
  if (!reload && !ownPoll.value) return;
  const busy = status.value?.running || ownPoll.value;
  timer = setTimeout(refresh, busy ? BUSY_EVERY_MS : IDLE_EVERY_MS);
}

async function refresh() {
  try {
    const next = await imagesApi.pollStatus();
    const previous = status.value;
    status.value = next;
    if (previous && next.finished > previous.finished) reload?.();
    const own = ownPoll.value;
    if (own && next.finished > own.after && !next.running) {
      toast.success('Poll finished, the page is up to date', {
        id: own.toastId,
      });
      ownPoll.value = null;
    }
  } catch {
    // the next check tries again
  }
  schedule();
}

async function start(request: () => Promise<PollStatus>) {
  if (ownPoll.value || status.value?.running) return;
  const toastId = toast.loading(
    'Polling registries and scanning images. This runs in the background and can take a few minutes.'
  );
  try {
    const before = await request();
    ownPoll.value = { after: before.finished, toastId };
    schedule();
  } catch (e: unknown) {
    toast.error(e instanceof Error ? e.message : 'The poll failed', {
      id: toastId,
    });
  }
}

/**
 * The image poll, shared by every image page and every user: `polling` is on while any
 * poll runs on the server. The page reloads (`onReload`) after each finished poll; the tab
 * that started a poll also gets a toast when it is done.
 */
export function useImagePoll(onReload: () => void) {
  onMounted(() => {
    reload = onReload;
    refresh();
  });
  onUnmounted(() => {
    if (reload === onReload) reload = null;
    schedule();
  });

  return {
    polling: computed(() => ownPoll.value !== null || !!status.value?.running),
    pollAll: () => start(imagesApi.pollAll),
    pollImage: (imageId: string) => start(() => imagesApi.poll(imageId)),
  };
}
