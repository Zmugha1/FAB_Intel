import { defineConfig } from "vitest/config";

// Screen tests for FAB's own pages. The Hub's screens are tested in the Hub.
export default defineConfig({
  test: {
    environment: "jsdom",
    include: ["src/**/*.test.tsx"],
  },
});
