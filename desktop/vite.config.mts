import { defineConfig } from 'vite';
import react from '@vitejs/plugin-react';

// base: './' —— 打包产物由 Electron 以 file:// 协议加载，必须用相对路径。
export default defineConfig({
  plugins: [react()],
  base: './',
  build: {
    outDir: 'dist',
    emptyOutDir: true,
    target: 'chrome130',
  },
  server: {
    port: 5199,
    strictPort: true,
  },
});