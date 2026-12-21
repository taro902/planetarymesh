import { defineConfig, devices } from "@playwright/test";

export default defineConfig({
  testDir: ".",
  timeout: 45_000,
  retries: 1,
  fullyParallel: true,
  reporter: [["list"], ["html", { open: "never" }]],
  use: {
    baseURL: process.env["PM_DEV_URL"] ?? "http:" + "/" + "/127.0.0.1:4173",
    trace: "retain-on-failure",
  },
  projects: [
    {
      name: "chromium-dawn",
      use: {
        ...devices["Desktop Chrome"],
        launchOptions: {
          args: [
            "--enable-unsafe-webgpu",
            "--use-gl=angle",
            "--use-angle=swiftshader",
            "--enable-features=Vulkan,SharedArrayBuffer",
          ],
        },
      },
      testMatch: /chromium_dawn_dcsctp\.spec\.ts/,
    },
    {
      name: "firefox-wgpu",
      use: {
        ...devices["Desktop Firefox"],
      },
      testMatch: /firefox_wgpu_sab_fallback\.spec\.ts/,
    },
    {
      name: "mobile-tbdr",
      use: {
        ...devices["Pixel 7"],
        deviceScaleFactor: 3,
        launchOptions: {
          args: [
            "--use-gl=angle",
            "--use-angle=swiftshader",
          ],
        },
      },
      testMatch: /mobile_tbdr_thermal_throttle\.spec\.ts/,
    },
    {
      name: "webkit-metal",
      use: {
        ...devices["Desktop Safari"],
      },
      testMatch: /webkit_metal_safari_itp\.spec\.ts/,
    },
  ],
});