<script setup lang="ts">
import { computed, ref } from 'vue';
import type { BuildDetail, ImageVulnerability, VulnCategory } from '@/types';
import SeverityBadge from './SeverityBadge.vue';

const props = defineProps<{ build: BuildDetail }>();

const GROUPS: { category: VulnCategory; title: string; help: string }[] = [
  {
    category: 'system',
    title: 'System packages',
    help: 'distro packages and runtimes, from the base image or the image itself',
  },
  {
    category: 'app',
    title: 'App dependencies',
    help: "language packages from the app's lockfiles",
  },
];
const LIMIT = 10;

const expanded = ref(new Set<VulnCategory>());

const groups = computed(() =>
  GROUPS.map((group) => ({
    ...group,
    rows: props.build.vulnerabilities.filter(
      (v) => v.category === group.category
    ),
  })).filter((group) => group.rows.length > 0)
);

function visible(category: VulnCategory, rows: ImageVulnerability[]) {
  return expanded.value.has(category) ? rows : rows.slice(0, LIMIT);
}

function toggle(category: VulnCategory) {
  const next = new Set(expanded.value);
  if (next.has(category)) next.delete(category);
  else next.add(category);
  expanded.value = next;
}
</script>

<template>
  <div class="space-y-6">
    <div v-if="groups.length === 0" class="text-base-content/70">
      No vulnerabilities with a fix.
    </div>
    <div v-for="group in groups" :key="group.category" class="space-y-2">
      <div class="flex flex-wrap items-baseline gap-2">
        <span class="font-semibold">{{ group.title }}</span>
        <span class="badge badge-sm badge-neutral">{{
          group.rows.length
        }}</span>
        <span class="text-sm text-base-content/70">{{ group.help }}</span>
      </div>
      <div class="overflow-x-auto">
        <table class="table table-sm">
          <thead>
            <tr>
              <th>Risk</th>
              <th>Severity</th>
              <th>Exploited</th>
              <th>Vulnerability</th>
              <th>Package</th>
              <th>Installed</th>
              <th>Fixed in</th>
            </tr>
          </thead>
          <tbody>
            <tr
              v-for="v in visible(group.category, group.rows)"
              :key="v.vuln_id"
            >
              <td class="font-mono text-sm">{{ v.risk.toFixed(1) }}</td>
              <td><SeverityBadge :severity="v.severity" /></td>
              <td>
                <SeverityBadge
                  v-if="v.kev"
                  severity="critical"
                  title="On CISA's list of known exploited vulnerabilities"
                  >exploited</SeverityBadge
                >
              </td>
              <td class="font-mono text-sm">
                <a
                  v-if="v.url"
                  :href="v.url"
                  target="_blank"
                  class="link link-hover"
                >
                  {{ v.vuln_id }}
                </a>
                <span v-else>{{ v.vuln_id }}</span>
              </td>
              <td>{{ v.packages }}</td>
              <td class="font-mono text-sm">{{ v.installed }}</td>
              <td class="font-mono text-sm">{{ v.fixed }}</td>
            </tr>
          </tbody>
        </table>
      </div>
      <button
        v-if="group.rows.length > LIMIT"
        class="btn btn-ghost btn-xs"
        @click="toggle(group.category)"
      >
        {{
          expanded.has(group.category)
            ? 'Show less'
            : `Show all ${group.rows.length}`
        }}
      </button>
    </div>
    <div v-if="build.not_fixable > 0" class="text-sm text-base-content/70">
      {{ build.not_fixable }} more without a fix (not listed).
    </div>
  </div>
</template>
