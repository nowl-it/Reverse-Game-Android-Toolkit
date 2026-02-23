import { invoke } from "@tauri-apps/api/core";
import { load } from "@tauri-apps/plugin-store";
import { create } from "zustand";

export type GameEngine =
	| "unity"
	| "unreal"
	| "godot"
	| "cocos2djs"
	| "unknown"
	| string;

export interface GameProfileConfig {
	id: string;
	name: string;
	package_id?: string;
	game_engine?: GameEngine;
	icon_path?: string;
	aes_key?: string;
	api_headers: Record<string, string>;
	api_body_template?: any;
	cdn_regex: string;
	is_builtin?: boolean;
}

export interface Game {
	id: string;
	name: string;
	is_builtin: boolean;
}

interface GameState {
	activeGameId: string;
	hasSelectedGame: boolean;
	games: Game[];
	isLoading: boolean;
	error: string | null;
	_hydrated: boolean;

	// Actions
	fetchGames: () => Promise<void>;
	fetchActiveGame: () => Promise<void>;
	setActiveGame: (id: string) => Promise<void>;
	clearActiveGame: () => Promise<void>;
	saveProfile: (config: GameProfileConfig) => Promise<void>;
	deleteProfile: (id: string) => Promise<void>;
	getProfileConfig: (id: string) => Promise<GameProfileConfig>;
	exportProfile: (id: string) => Promise<string>;
	exportProfileToFile: (id: string) => Promise<boolean>;
	importProfile: (json: string) => Promise<GameProfileConfig>;
	importProfileFromFile: () => Promise<GameProfileConfig | null>;
	getActivePackageId: () => Promise<string | null>;
	getActiveGameEngine: () => Promise<string>;
	_hydrate: () => Promise<void>;
}

// Helper to persist game selection to Tauri store
async function persistGameSelection(
	activeGameId: string,
	hasSelectedGame: boolean,
) {
	try {
		const store = await load("setting.json");
		await store.set("game-selection", { activeGameId, hasSelectedGame });
		await store.save();
	} catch (error) {
		console.error("Failed to persist game selection:", error);
	}
}

// Helper to load persisted game selection
async function loadGameSelection(): Promise<{
	activeGameId: string;
	hasSelectedGame: boolean;
} | null> {
	try {
		const store = await load("setting.json");
		const data = await store.get<{
			activeGameId: string;
			hasSelectedGame: boolean;
		}>("game-selection");
		return data || null;
	} catch (error) {
		console.error("Failed to load game selection:", error);
		return null;
	}
}

export const useGameStore = create<GameState>((set, get) => ({
	activeGameId: "",
	hasSelectedGame: false,
	games: [],
	isLoading: false,
	error: null,
	_hydrated: false,

	_hydrate: async () => {
		const saved = await loadGameSelection();
		if (saved) {
			set({
				activeGameId: saved.activeGameId,
				hasSelectedGame: saved.hasSelectedGame,
				_hydrated: true,
			});
			// Sync with backend
			if (saved.hasSelectedGame && saved.activeGameId) {
				try {
					await invoke("set_active_game", {
						gameId: saved.activeGameId,
					});
				} catch {
					// Ignore — backend might already be in sync
				}
			}
		} else {
			set({ _hydrated: true });
		}
	},

	fetchGames: async () => {
		set({ isLoading: true, error: null });
		try {
			const gamesList =
				await invoke<[string, string, boolean][]>("list_games");
			const games = gamesList.map(([id, name, is_builtin]) => ({
				id,
				name,
				is_builtin,
			}));
			set({ games, isLoading: false });
		} catch (error) {
			set({ error: String(error), isLoading: false });
		}
	},

	fetchActiveGame: async () => {
		try {
			const activeId = await invoke<string>("get_active_game");
			set({ activeGameId: activeId });
		} catch (error) {
			console.error("Failed to fetch active game:", error);
		}
	},

	setActiveGame: async (id: string) => {
		set({ isLoading: true, error: null });
		try {
			await invoke("set_active_game", { gameId: id });
			set({ activeGameId: id, hasSelectedGame: true, isLoading: false });
			await persistGameSelection(id, true);
		} catch (error) {
			set({ error: String(error), isLoading: false });
		}
	},

	clearActiveGame: async () => {
		set({ activeGameId: "", hasSelectedGame: false });
		await persistGameSelection("", false);
	},

	saveProfile: async (config: GameProfileConfig) => {
		set({ isLoading: true, error: null });
		try {
			await invoke("save_profile", { config });
			await get().fetchGames();
			set({ isLoading: false });
		} catch (error) {
			set({ error: String(error), isLoading: false });
			throw error;
		}
	},

	deleteProfile: async (id: string) => {
		set({ isLoading: true, error: null });
		try {
			await invoke("delete_profile", { id });
			await get().fetchGames();
			set({ isLoading: false });
		} catch (error) {
			set({ error: String(error), isLoading: false });
			throw error;
		}
	},

	getProfileConfig: async (id: string) => {
		try {
			return await invoke<GameProfileConfig>("get_profile_config", {
				id,
			});
		} catch (error) {
			throw error;
		}
	},

	exportProfile: async (id: string) => {
		try {
			return await invoke<string>("export_profile_json", { id });
		} catch (error) {
			throw error;
		}
	},

	exportProfileToFile: async (id: string) => {
		try {
			const json = await invoke<string>("export_profile_json", { id });
			const { save } = await import("@tauri-apps/plugin-dialog");
			const filePath = await save({
				defaultPath: `${id}-profile.json`,
				filters: [{ name: "Profile JSON", extensions: ["json"] }],
				title: "Export Game Profile",
			});
			if (!filePath) return false;
			await invoke("write_text_file", {
				path: filePath,
				content: json,
			});
			return true;
		} catch (error) {
			throw error;
		}
	},

	importProfile: async (json: string) => {
		try {
			const config = await invoke<GameProfileConfig>(
				"import_profile_json",
				{ json },
			);
			await get().fetchGames();
			return config;
		} catch (error) {
			throw error;
		}
	},

	importProfileFromFile: async () => {
		try {
			const { open } = await import("@tauri-apps/plugin-dialog");
			const selected = await open({
				multiple: false,
				filters: [
					{
						name: "Profile JSON",
						extensions: ["json"],
					},
				],
				title: "Import Game Profile",
			});
			if (!selected) return null;
			const filePath = typeof selected === "string" ? selected : selected;
			const json = await invoke<string>("read_text_file", {
				path: filePath,
			});
			const config = await invoke<GameProfileConfig>(
				"import_profile_json",
				{ json },
			);
			await get().fetchGames();
			return config;
		} catch (error) {
			throw error;
		}
	},

	getActivePackageId: async () => {
		try {
			return await invoke<string | null>("get_active_package_id");
		} catch {
			return null;
		}
	},

	getActiveGameEngine: async () => {
		try {
			return await invoke<string>("get_active_game_engine");
		} catch {
			return "unknown";
		}
	},
}));
