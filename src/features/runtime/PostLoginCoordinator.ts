import { runtimeLogger } from "./RuntimeLogger";
import { invoke } from "@tauri-apps/api/core";
import { syncService } from "../sync/SyncService";
import { deleteSyncService } from "../sync/DeleteSyncService";
import { backupScheduler } from "../backup/BackupScheduler";
import { syncCommandPoller } from "../sync/SyncCommandPoller";
import { mobileDevicesService } from "../api/MobileDevicesService";
import { posService } from "../pos/PosService";
import { businessConfigService, printerService } from "../config/BusinessConfigService";
import { APP_VERSION, getLocalBuildId } from "../update/UpdateService";
import { supabaseConnection } from "../../infrastructure/supabase/SupabaseClient";
import { appCache } from "../../infrastructure/AppCache";
import { rolesService } from "../roles/RolesService";
import { databaseManager } from "../../infrastructure/sqlite/DatabaseManager";

export type RuntimeContext = {
  tenantId: string;
  tenantName: string;
  tenantAddress?: string;
  syncEnabled: boolean;
  isDemo?: boolean;
};

interface RuntimeService {
  start(context: RuntimeContext): Promise<void>;
  stop(): Promise<void>;
}

class MadPostApiServer {
  async start(context: RuntimeContext, dbPath: string) {
    const result = await invoke<NativeRuntimeResult>("start_mobile_api", {
      tenantId: context.tenantId,
      tenantName: context.tenantName,
      tenantAddress: context.tenantAddress ?? "",
      dbPath,
    });
    runtimeLogger.info("MadPostApiServer", result.message, { active: result.active, tenantId: context.tenantId, dbPath });
  }
  async stop() { const result = await invoke<NativeRuntimeResult>("stop_mobile_api"); runtimeLogger.info("MadPostApiServer", result.message, { active: result.active }); }
}

class MdnsPublisher implements RuntimeService {
  async start(context: RuntimeContext) {
    const result = await invoke<NativeRuntimeResult>("publish_mdns", { tenantId: context.tenantId, tenantName: context.tenantName, tenantAddress: context.tenantAddress ?? "" });
    runtimeLogger.info("MdnsPublisher", result.message, { active: result.active, tenantName: context.tenantName });
  }
  async stop() { const result = await invoke<NativeRuntimeResult>("unpublish_mdns"); runtimeLogger.info("MdnsPublisher", result.message, { active: result.active }); }
}

type NativeRuntimeResult = { active: boolean; message: string };

class WindowsBackupTaskManager implements RuntimeService {
  async start() {
    try {
      const result = await invoke<{ skipped: boolean; messages: string[] }>("ensure_scheduled_tasks_registered");
      for (const message of result.messages) runtimeLogger.info("WindowsBackupTaskManager", message, { skipped: result.skipped });
    } catch (error) {
      runtimeLogger.error("WindowsBackupTaskManager", "No fue posible registrar tareas de backup.", error);
    }
  }
  async stop() {}
}

/** Devuelve la ruta absoluta al archivo SQLite activo (produccion o demo). */
async function resolveActiveDbPath(): Promise<string> {
  const { appDataDir, join } = await import("@tauri-apps/api/path");
  const base = await appDataDir();
  const filename = databaseManager.isDemoMode() ? "madpost_demo.db" : "madpost.db";
  return join(base, filename);
}

class PostLoginCoordinator {
  private activeTenantId: string | null = null;
  // Servicios ligados a la sesion Desktop: se detienen en logout/switch de usuario.
  // En modo demo no se arrancan: sync, backup ni comandos remotos.
  private readonly sessionServices: RuntimeService[] = [
    syncService, deleteSyncService, backupScheduler, new WindowsBackupTaskManager(), syncCommandPoller,
  ];
  // Servicios de red: persisten mientras la app este abierta, independientes de la sesion Desktop.
  // Funcionan tanto en modo normal como en modo demo.
  private readonly networkApiServer = new MadPostApiServer();
  private readonly networkMdns = new MdnsPublisher();
  // Clave de contexto de red activo: "tenantId:dbFilename:demo|prod"
  // Permite detectar cambios de contexto reales (ej. logout demo -> produccion con mismo tenantId)
  private networkContextKey: string | null = null;

  async start(context: RuntimeContext) {
    if (this.activeTenantId === context.tenantId && !context.isDemo) {
      runtimeLogger.info("PostLoginCoordinator", "Servicios ya inicializados para la sesion actual.", { tenantId: context.tenantId });
      return;
    }
    if (this.activeTenantId) await this.stopSessionServices();
    this.activeTenantId = context.tenantId;
    runtimeLogger.info("PostLoginCoordinator", "Iniciando servicios posteriores al login.", { tenantId: context.tenantId, syncEnabled: context.syncEnabled, isDemo: context.isDemo ?? false });

    // En modo demo no se arrancan servicios de sesion: sync, backup, comandos remotos
    if (!context.isDemo) {
      for (const service of this.sessionServices) {
        try { await service.start(context); } catch (error) { runtimeLogger.error("PostLoginCoordinator", "No fue posible inicializar un servicio.", error); }
      }
      void rolesService.ensureSystemRoles(context.tenantId).catch((error) =>
        runtimeLogger.error("PostLoginCoordinator", "No fue posible inicializar roles del sistema.", error),
      );
      const { ensureDemoUser } = await import("../auth/AuthService");
      void ensureDemoUser(context.tenantId).catch((error) =>
        runtimeLogger.error("PostLoginCoordinator", "No fue posible inicializar el usuario demo.", error),
      );
    }

    // El servidor HTTP funciona en modo normal y en modo demo
    await this.startNetworkServices(context);

    void this.reportAppVersion(context.tenantId);
    void this.warmupCache();
    runtimeLogger.info("PostLoginCoordinator", "Inicializacion posterior al login completada.", { tenantId: context.tenantId });
  }

  private async startNetworkServices(context: RuntimeContext) {
    const mobileEnabled = await mobileDevicesService.loadAutoStart().catch(() => false);
    if (!mobileEnabled) {
      runtimeLogger.info("PostLoginCoordinator", "Servidor local omitido por configuracion.", {});
      return;
    }

    const dbPath = await resolveActiveDbPath();
    const contextKey = `${context.tenantId}:${dbPath}:${context.isDemo ? "demo" : "prod"}`;

    if (this.networkContextKey === contextKey) {
      runtimeLogger.info("PostLoginCoordinator", "Servidor local ya activo para este contexto.", { contextKey });
      return;
    }

    // Contexto diferente al activo: el guard en start_api de Rust detectara la clave distinta
    // y detendra el servidor anterior antes de iniciar el nuevo.
    try {
      await this.networkApiServer.start(context, dbPath);
      this.networkContextKey = contextKey;
    } catch (error) {
      runtimeLogger.error("PostLoginCoordinator", "No fue posible inicializar el servidor local.", error);
    }
    try { await this.networkMdns.start(context); } catch (error) { runtimeLogger.error("PostLoginCoordinator", "No fue posible publicar mDNS.", error); }
  }

  private async reportAppVersion(tenantId: string) {
    if (import.meta.env.DEV) return;
    try {
      const buildId = await getLocalBuildId();
      await supabaseConnection.getClient().from("tenants").update({ app_version: APP_VERSION }).eq("id", tenantId);
      runtimeLogger.info("PostLoginCoordinator", "app_version reportada.", { version: APP_VERSION, buildId: buildId || "(sin build_id)" });
    } catch (error) {
      runtimeLogger.error("PostLoginCoordinator", "No fue posible reportar app_version.", error);
    }
  }

  private async warmupCache() {
    await Promise.allSettled([
      posService.categories(),
      posService.additions(),
      posService.sauces(),
      businessConfigService.load(),
      businessConfigService.deliveryTypes(),
      printerService.list(),
    ]);
    runtimeLogger.info("PostLoginCoordinator", "Cache precargado.", {});
  }

  private async stopSessionServices() {
    for (const service of [...this.sessionServices].reverse()) await service.stop();
    appCache.invalidateAll();
    this.activeTenantId = null;
    runtimeLogger.info("PostLoginCoordinator", "Servicios de sesion detenidos.");
  }

  async stop() {
    // stop() solo detiene servicios de sesion. Los servicios de red (HTTP + mDNS)
    // persisten hasta el cierre de la app y son detenidos por el handler RunEvent::Exit en Rust.
    await this.stopSessionServices();
  }
}

export const postLoginCoordinator = new PostLoginCoordinator();
