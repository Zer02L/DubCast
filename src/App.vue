<script setup lang="ts">
import { computed } from "vue";
import TopBarView from "@/views/TopBarView.vue";
import StudioView from "@/views/StudioView.vue";

const viewName = computed(() => {
  const params = new URLSearchParams(window.location.search);
  return params.get("view") === "topbar" ? "topbar" : "studio";
});
</script>

<template>
  <TopBarView v-if="viewName === 'topbar'" />
  <StudioView v-else />
</template>
