/// <reference types="vite/client" />

interface Window {
  __CRAFTSHARP_SETTINGS_EXISTS__?: boolean;
  __CRAFTSHARP_MOVED__?: [string, string][];
}

declare module "virtual:minecraft-assets" {
  const value: {
    textures: string[];
    models: string[];
    animations: string[];
  };
  export default value;
}
