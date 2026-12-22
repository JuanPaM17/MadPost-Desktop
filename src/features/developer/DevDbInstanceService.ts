import { databaseManager } from "../../infrastructure/sqlite/DatabaseManager";

export type DevDbInstance = {
  id: string;
  name: string;
  filename: string; // e.g. "madpost.db" or "madpost_dev_papacitas.db"
};

const DEFAULT_INSTANCE: DevDbInstance = {
  id: "default",
  name: "Principal",
  filename: "madpost.db",
};

const LS_INSTANCES = "dev_db_instances";
const LS_ACTIVE = "dev_db_active_id";

function slugify(name: string): string {
  return name.trim().toLowerCase().replace(/\s+/g, "_").replace(/[^a-z0-9_]/g, "");
}

class DevDbInstanceService {
  getAll(): DevDbInstance[] {
    if (!import.meta.env.DEV) return [DEFAULT_INSTANCE];
    try {
      const raw = localStorage.getItem(LS_INSTANCES);
      const list: DevDbInstance[] = raw ? JSON.parse(raw) : [];
      // Ensure default is always first
      if (!list.find((i) => i.id === "default")) list.unshift(DEFAULT_INSTANCE);
      return list;
    } catch {
      return [DEFAULT_INSTANCE];
    }
  }

  getActive(): DevDbInstance {
    if (!import.meta.env.DEV) return DEFAULT_INSTANCE;
    const activeId = localStorage.getItem(LS_ACTIVE) ?? "default";
    return this.getAll().find((i) => i.id === activeId) ?? DEFAULT_INSTANCE;
  }

  getActiveDbPath(): string {
    return `sqlite:${this.getActive().filename}`;
  }

  getActiveFilename(): string {
    return this.getActive().filename;
  }

  async setActive(id: string): Promise<void> {
    localStorage.setItem(LS_ACTIVE, id);
    await databaseManager.resetPrimary();
    window.location.reload();
  }

  async addInstance(name: string, fileBytes: Uint8Array): Promise<DevDbInstance> {
    const slug = slugify(name) || `db_${Date.now()}`;
    const filename = `madpost_dev_${slug}.db`;
    const { writeFile, BaseDirectory } = await import("@tauri-apps/plugin-fs");
    await writeFile(filename, fileBytes, { baseDir: BaseDirectory.AppData });

    const instance: DevDbInstance = { id: `dev_${slug}_${Date.now()}`, name: name.trim(), filename };
    const list = this.getAll().filter((i) => i.id !== "default");
    list.push(instance);
    // Re-add default at front
    localStorage.setItem(LS_INSTANCES, JSON.stringify([DEFAULT_INSTANCE, ...list]));
    return instance;
  }

  addEmptyInstance(name: string): DevDbInstance {
    const slug = slugify(name) || `db_${Date.now()}`;
    const filename = `madpost_dev_${slug}.db`;
    const instance: DevDbInstance = { id: `dev_${slug}_${Date.now()}`, name: name.trim(), filename };
    const list = this.getAll().filter((i) => i.id !== "default");
    list.push(instance);
    localStorage.setItem(LS_INSTANCES, JSON.stringify([DEFAULT_INSTANCE, ...list]));
    return instance;
  }

  /** Cambia el nombre y opcionalmente reemplaza el archivo de la instancia. */
  async editInstance(id: string, newName: string, fileBytes?: Uint8Array): Promise<void> {
    if (id === "default") return;
    const list = this.getAll();
    const instance = list.find((i) => i.id === id);
    if (!instance) return;

    if (fileBytes) {
      const { writeFile, BaseDirectory } = await import("@tauri-apps/plugin-fs");
      await writeFile(instance.filename, fileBytes, { baseDir: BaseDirectory.AppData });
      // If this is the active db, reset connection so next access reopens the new file
      const activeId = localStorage.getItem(LS_ACTIVE) ?? "default";
      if (activeId === id) await databaseManager.resetPrimary();
    }

    const updated = list.map((i) => i.id === id ? { ...i, name: newName.trim() } : i);
    localStorage.setItem(LS_INSTANCES, JSON.stringify(updated));
  }

  async removeInstance(id: string): Promise<void> {
    if (id === "default") return;
    const instance = this.getAll().find((i) => i.id === id);
    if (!instance) return;

    // If removing the active one, switch back to default first
    const activeId = localStorage.getItem(LS_ACTIVE) ?? "default";
    if (activeId === id) {
      localStorage.setItem(LS_ACTIVE, "default");
      await databaseManager.resetPrimary();
    }

    // Delete the file
    try {
      const { remove, exists, BaseDirectory } = await import("@tauri-apps/plugin-fs");
      if (await exists(instance.filename, { baseDir: BaseDirectory.AppData })) {
        await remove(instance.filename, { baseDir: BaseDirectory.AppData });
      }
    } catch { /* ignorar si no existe */ }

    const list = this.getAll().filter((i) => i.id !== id && i.id !== "default");
    localStorage.setItem(LS_INSTANCES, JSON.stringify([DEFAULT_INSTANCE, ...list]));

    // If we switched away reload
    if (activeId === id) window.location.reload();
  }
}

export const devDbInstanceService = new DevDbInstanceService();
