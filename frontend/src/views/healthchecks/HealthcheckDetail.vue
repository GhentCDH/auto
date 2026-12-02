<script setup lang="ts">
import { ref, computed } from 'vue';
import { toast } from 'vue-sonner';
import { healthchecksApi } from '@/api';
import type {
  HealthcheckWithRelations,
  HealthcheckExecuteResult,
} from '@/types';
import EntityDetail from '@/components/common/EntityDetail.vue';
import StatusBadge from '@/components/common/StatusBadge.vue';
import HealthPlot from '@/components/common/HealthPlot.vue';
import HealthcheckForm from '@/components/forms/HealthcheckForm.vue';
import { Bell } from 'lucide-vue-next';
import { formatDateTime } from '@/utils/dates';

const syncLoading = ref(false);

const executeLoading = ref(false);
const executeResult = ref<HealthcheckExecuteResult | null>(null);

const entityDetailRef = ref<InstanceType<typeof EntityDetail> | null>(null);

const healthcheck = computed(
  () => entityDetailRef.value?.entity as HealthcheckWithRelations | null
);

async function executeHealthcheck() {
  if (!healthcheck.value) return;
  executeLoading.value = true;
  executeResult.value = null;
  try {
    const promise = healthchecksApi.execute(healthcheck.value.id);
    toast.promise(promise, {
      loading: 'Executing healthcheck...',
      success: (result: HealthcheckExecuteResult) =>
        result.success
          ? `Healthcheck passed (${result.status_code})`
          : `Healthcheck failed (${result.status_code || result.error})`,
      error: (e: unknown) =>
        e instanceof Error ? e.message : 'Execute failed',
    });
    executeResult.value = await promise;
  } catch {
    // Error already shown by toast.promise
  } finally {
    executeLoading.value = false;
  }
}

function buildUrl(hc: HealthcheckWithRelations): string {
  return `${hc.protocol}://${hc.domain_fqdn}${hc.path}`;
}

function formatHeaders(
  headers: Record<string, string> | null
): Array<{ key: string; value: string }> {
  if (!headers) return [];
  return Object.entries(headers).map(([key, value]) => ({ key, value }));
}

async function syncKuma() {
  if (healthcheck.value === null) return;
  syncLoading.value = true;
  try {
    const promise = healthchecksApi.syncKumaOne(healthcheck.value.id);
    toast.promise(promise, {
      loading: 'Syncing to Kuma...',
      success: 'Kuma sync completed',
      error: (e: unknown) => (e instanceof Error ? e.message : 'Sync failed'),
    });
    await promise;
    entityDetailRef.value?.loadData?.();
  } catch {
    // Error already shown by toast.promise
  } finally {
    syncLoading.value = false;
  }
}

async function goToKuma() {
  const url = await healthchecksApi.kumaEndpoint();
  const kuma_id = healthcheck.value?.kuma_id;
  if (kuma_id != null) window.open(`${url.url}dashboard/${kuma_id}`, '_blank');
}
</script>

<template>
  <EntityDetail
    ref="entityDetailRef"
    entity-name="Healthcheck"
    list-path="/healthchecks"
    :fetch-fn="
      healthchecksApi.get as (
        id: string
      ) => Promise<{ id: string; name: string }>
    "
    :update-fn="
      healthchecksApi.update as (id: string, data: unknown) => Promise<unknown>
    "
    :delete-fn="healthchecksApi.delete"
  >
    <template #status="{ entity }">
      <span class="flex items-center gap-2">
        <StatusBadge
          :status="
            (entity as HealthcheckWithRelations).is_enabled
              ? 'active'
              : 'inactive'
          "
        />
        <span
          v-if="(entity as HealthcheckWithRelations).notifications"
          title="Notifications enabled"
          class="inline-flex"
        >
          <Bell class="w-4 h-4 text-primary" />
        </span>
      </span>
    </template>

    <template #details="{ entity }">
      <div class="grid grid-cols-2 gap-4">
        <div>
          <div class="text-sm text-base-content/70">URL</div>
          <div class="font-mono text-sm break-all">
            {{ buildUrl(entity as HealthcheckWithRelations) }}
          </div>
        </div>
        <div>
          <div class="text-sm text-base-content/70">Method</div>
          <div>
            <span class="badge badge-outline">{{
              (entity as HealthcheckWithRelations).method
            }}</span>
          </div>
        </div>
        <div>
          <div class="text-sm text-base-content/70">Expected Status</div>
          <div>{{ (entity as HealthcheckWithRelations).expected_status }}</div>
        </div>
        <div>
          <div class="text-sm text-base-content/70">Timeout</div>
          <div>
            {{ (entity as HealthcheckWithRelations).timeout_seconds }} seconds
          </div>
        </div>
        <div>
          <div class="text-sm text-base-content/70">Kuma Interval</div>
          <div>{{ (entity as HealthcheckWithRelations).interval }} seconds</div>
        </div>
        <div v-if="(entity as HealthcheckWithRelations).kuma_id">
          <div class="text-sm text-base-content/70">Kuma Monitor ID</div>
          <div class="font-mono">
            <button
              class="badge badge-outline cursor-pointer transition-all hover:shadow-sm hover:bg-base-content/10"
              @click="goToKuma"
            >
              #{{ (entity as HealthcheckWithRelations).kuma_id }}
            </button>
          </div>
        </div>
        <div
          v-if="(entity as HealthcheckWithRelations).kuma_id"
          class="col-span-2"
        >
          <div class="text-sm text-base-content/70 mb-1">
            Uptime (last hour)
          </div>
          <div class="h-6">
            <HealthPlot
              :kuma-id="(entity as HealthcheckWithRelations).kuma_id!"
              :tick-width="6"
              :max-ticks="80"
            />
          </div>
        </div>
        <div v-if="(entity as HealthcheckWithRelations).expected_body">
          <div class="text-sm text-base-content/70">Expected Body</div>
          <div class="font-mono text-sm">
            {{ (entity as HealthcheckWithRelations).expected_body }}
          </div>
        </div>
        <div>
          <div class="text-sm text-base-content/70">Target</div>
          <router-link
            v-if="(entity as HealthcheckWithRelations).application_id"
            :to="`/applications/${(entity as HealthcheckWithRelations).application_id}`"
            class="link link-hover"
          >
            {{ (entity as HealthcheckWithRelations).application_name }}
          </router-link>
          <router-link
            v-else-if="(entity as HealthcheckWithRelations).service_id"
            :to="`/services/${(entity as HealthcheckWithRelations).service_id}`"
            class="link link-hover"
          >
            {{ (entity as HealthcheckWithRelations).service_name }}
          </router-link>
        </div>
        <div>
          <div class="text-sm text-base-content/70">Domain</div>
          <router-link
            :to="`/domains/${(entity as HealthcheckWithRelations).domain_id}`"
            class="link link-hover"
          >
            {{ (entity as HealthcheckWithRelations).domain_fqdn }}
          </router-link>
        </div>
        <div>
          <div class="text-sm text-base-content/70">Kuma Uptime Syncing</div>
          <button
            class="btn btn-outline btn-primary mt-2"
            :disabled="syncLoading"
            @click="syncKuma"
          >
            <span
              v-if="syncLoading"
              class="loading loading-spinner loading-sm"
            />
            <span class="relative">
              Sync Kuma
              <span
                v-if="
                  !syncLoading &&
                  (entity as HealthcheckWithRelations).kuma_dirty
                "
                class="absolute -top-1 -right-3 w-2.5 h-2.5 rounded-full bg-warning"
                title="Local changes not synced to Kuma"
              />
            </span>
          </button>
        </div>
      </div>

      <!-- Retry Configuration -->
      <div
        v-if="(entity as HealthcheckWithRelations).retry > 0"
        class="mt-4 grid grid-cols-2 gap-4"
      >
        <div>
          <div class="text-sm text-base-content/70">Retry Count</div>
          <div>{{ (entity as HealthcheckWithRelations).retry }}</div>
        </div>
        <div>
          <div class="text-sm text-base-content/70">Retry Interval</div>
          <div>
            {{ (entity as HealthcheckWithRelations).retry_interval }} seconds
          </div>
        </div>
      </div>

      <!-- HTTP Basic Auth -->
      <div
        v-if="(entity as HealthcheckWithRelations).http_auth_user"
        class="mt-4"
      >
        <div class="text-sm text-base-content/70">HTTP Basic Auth</div>
        <div class="flex items-center gap-2">
          <span class="badge badge-outline badge-sm">Configured</span>
          <span class="text-sm text-base-content/70"
            >User:
            {{ (entity as HealthcheckWithRelations).http_auth_user }}</span
          >
        </div>
      </div>

      <!-- Request Body -->
      <div
        v-if="(entity as HealthcheckWithRelations).request_body"
        class="mt-4"
      >
        <div class="text-sm text-base-content/70 mb-1">
          Request Body ({{
            (entity as HealthcheckWithRelations).request_body_encoding
          }})
        </div>
        <pre
          class="bg-base-200 rounded-box p-3 text-xs font-mono overflow-x-auto max-h-40"
          >{{ (entity as HealthcheckWithRelations).request_body }}</pre
        >
      </div>

      <!-- Custom Headers -->
      <div
        v-if="
          (entity as HealthcheckWithRelations).parsed_headers &&
          Object.keys((entity as HealthcheckWithRelations).parsed_headers || {})
            .length > 0
        "
        class="mt-4"
      >
        <div class="text-sm text-base-content/70 mb-2">Custom Headers</div>
        <div class="overflow-x-auto">
          <table class="table table-xs">
            <thead>
              <tr>
                <th>Header</th>
                <th>Value</th>
              </tr>
            </thead>
            <tbody>
              <tr
                v-for="h in formatHeaders(
                  (entity as HealthcheckWithRelations).parsed_headers
                )"
                :key="h.key"
              >
                <td class="font-mono">{{ h.key }}</td>
                <td class="font-mono">{{ h.value }}</td>
              </tr>
            </tbody>
          </table>
        </div>
      </div>

      <!-- Notes -->
      <div v-if="(entity as HealthcheckWithRelations).notes" class="mt-4">
        <div class="text-sm text-base-content/70">Notes</div>
        <div>{{ (entity as HealthcheckWithRelations).notes }}</div>
      </div>
    </template>

    <template #relations="{ entity }">
      <h2 class="card-title mb-4">Execute Healthcheck</h2>

      <button
        class="btn btn-primary w-full mb-4"
        :disabled="executeLoading"
        @click="executeHealthcheck"
      >
        <span
          v-if="executeLoading"
          class="loading loading-spinner loading-sm"
        />
        {{ executeLoading ? 'Executing...' : 'Run Healthcheck' }}
      </button>

      <!-- Execute Result -->
      <div v-if="executeResult" class="space-y-4">
        <div
          class="alert"
          :class="executeResult.success ? 'alert-success' : 'alert-error'"
        >
          <div>
            <div class="font-bold">
              {{ executeResult.success ? 'Success' : 'Failed' }}
            </div>
            <div class="text-sm">
              <span v-if="executeResult.status_code">
                Status: {{ executeResult.status_code }}
              </span>
              <span v-if="executeResult.error">
                Error: {{ executeResult.error }}
              </span>
            </div>
          </div>
        </div>

        <div class="grid grid-cols-2 gap-4 text-sm">
          <div>
            <div class="text-base-content/70">Response Time</div>
            <div>{{ executeResult.response_time_ms }}ms</div>
          </div>
          <div v-if="executeResult.body_match !== null">
            <div class="text-base-content/70">Body Match</div>
            <div>
              <span
                class="badge"
                :class="
                  executeResult.body_match ? 'badge-success' : 'badge-error'
                "
              >
                {{ executeResult.body_match ? 'Matched' : 'No Match' }}
              </span>
            </div>
          </div>
          <div class="col-span-2">
            <div class="text-base-content/70">URL Tested</div>
            <div class="font-mono text-xs break-all">
              {{ executeResult.url }}
            </div>
          </div>
          <div class="col-span-2">
            <div class="text-base-content/70">Executed At</div>
            <div>
              {{ formatDateTime(executeResult.executed_at, true) }}
            </div>
          </div>
        </div>
      </div>
    </template>

    <template #form="{ entity, onSubmit, onCancel }">
      <HealthcheckForm
        :healthcheck="entity as HealthcheckWithRelations"
        @submit="onSubmit"
        @cancel="onCancel"
      />
    </template>
  </EntityDetail>
</template>
