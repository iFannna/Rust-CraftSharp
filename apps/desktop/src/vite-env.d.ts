/// <reference types="vite/client" />

interface Window {
  __CRAFTSHARP_SNAPSHOT__?: {
    config: Record<string, unknown> | null;
    gen: number;
  };
}

declare module "virtual:minecraft-assets" {
  const value: {
    textures: string[];
    models: string[];
    animations: string[];
  };
  export default value;
}
