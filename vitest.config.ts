import { defineConfig } from "vitest/config";

export default defineConfig({
  test: {
    include: ["tests/**/*.test.ts"],
    environment: "node",
    // Component matches take a while: they build the components if needed, then play.
    testTimeout: 300_000,
    hookTimeout: 300_000,
    globalSetup: "tests/setup/components.ts",
  },
});
