/**
 * Adaptador Desktop para ServerContract.
 *
 * Delega en el comando Tauri "mobile_api_status" que ya existe.
 * Solo se importa desde el bundle Desktop; el bundle web nunca lo referencia.
 */

import { invoke } from "@tauri-apps/api/core";
import type { ServerContract, ServerStatus } from "../contracts/ServerContract";

/** Tipo devuelto por el comando Rust mobile_api_status. */
interface NativeApiStatus {
  active: boolean;
  port: number;
  local_ip: string | null;
  local_ips: string[];
  // state y clients no se usan aqui
}

class DesktopServerAdapterImpl implements ServerContract {
  async status(): Promise<ServerStatus> {
    try {
      const native = await invoke<NativeApiStatus>("mobile_api_status");
      return {
        active: native.active,
        version: __MADPOST_VERSION__,
        port: native.port,
        primaryIp: native.local_ip ?? null,
        localIps: native.local_ips ?? [],
      };
    } catch {
      return { active: false, version: __MADPOST_VERSION__, port: 8765, primaryIp: null, localIps: [] };
    }
  }
}

export const desktopServerAdapter: ServerContract = new DesktopServerAdapterImpl();
