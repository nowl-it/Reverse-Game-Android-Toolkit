import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { useEffect, useState } from "react";
import { useAppSettingStore } from "@/store/app/setting";
import type { DependencyStatus, SetupProgress } from "@/types/tauri";
import { log } from "@/utils/logger";

export interface DependencyState {
	checking: boolean;
	dependencies: DependencyStatus[];
	allAvailable: boolean;
	setupProgress: Map<string, SetupProgress>;
	error?: string;
}

/**
 * Hook to manage application dependencies (tools)
 * Checks on mount and provides methods to setup missing tools
 */
export function useDependencies() {
	const toolsDirectory = useAppSettingStore((state) => state.toolsDirectory);
	const [state, setState] = useState<DependencyState>({
		checking: true,
		dependencies: [],
		allAvailable: false,
		setupProgress: new Map(),
	});

	// Listen for setup progress events
	useEffect(() => {
		const unlisten = listen<SetupProgress>("tool-setup-progress", (event) => {
			const progress = event.payload;
			setState((prev) => {
				const newProgress = new Map(prev.setupProgress);
				newProgress.set(progress.tool, progress);
				return { ...prev, setupProgress: newProgress };
			});

			// Log with detailed info including paths
			const logMessage = `${progress.tool} - ${progress.stage} (${progress.progress}%)`;
			log.info(logMessage, "Dependencies", {
				message: progress.message,
				stage: progress.stage,
				progress: progress.progress,
			});

			// Log URLs and paths specifically for visibility
			if (progress.message.includes("Downloading from:")) {
				log.info(
					`Download URL: ${progress.message.replace("Downloading from: ", "")}`,
					"Dependencies",
				);
			} else if (progress.message.includes("Saving to:")) {
				log.info(`Save path: ${progress.message.replace("Saving to: ", "")}`, "Dependencies");
			} else if (progress.message.includes("Installing to:")) {
				log.info(
					`Install path: ${progress.message.replace("Installing to: ", "")}`,
					"Dependencies",
				);
			} else if (progress.message.includes("Cloning from:")) {
				log.info(`Clone URL: ${progress.message.replace("Cloning from: ", "")}`, "Dependencies");
			}
		});

		return () => {
			void unlisten.then((fn) => fn());
		};
	}, []);

	/**
	 * Check all required dependencies
	 */
	const checkDependencies = async () => {
		setState((prev) => ({ ...prev, checking: true, error: undefined }));

		try {
			const deps = await invoke<[string, boolean][]>("check_dependencies", {
				installPath: toolsDirectory,
			});
			const dependencies = deps.map(([name, available]) => ({
				name,
				available,
			}));

			const allAvailable = dependencies.every((d) => d.available);

			setState((prev) => ({
				...prev,
				checking: false,
				dependencies,
				allAvailable,
			}));

			log.info("Dependency check complete", "Dependencies", {
				allAvailable,
				missing: dependencies.filter((d) => !d.available).map((d) => d.name),
			});

			return dependencies;
		} catch (error) {
			const errorMsg = error instanceof Error ? error.message : String(error);
			setState((prev) => ({
				...prev,
				checking: false,
				error: errorMsg,
			}));
			log.error("Failed to check dependencies", "Dependencies", error);
			throw error;
		}
	};

	// Check dependencies on mount
	// biome-ignore lint/correctness/useExhaustiveDependencies: only check on mount
	useEffect(() => {
		void checkDependencies();
	}, []);

	/**
	 * Setup all missing dependencies
	 */
	const setupAllDependencies = async () => {
		log.info("Starting setup for all missing dependencies", "Dependencies");

		try {
			await invoke("setup_dependencies", { installPath: toolsDirectory });
			// Re-check after setup
			await checkDependencies();
			log.info("All dependencies setup complete", "Dependencies");
		} catch (error) {
			log.error("Failed to setup dependencies", "Dependencies", error);
			throw error;
		}
	};

	/**
	 * Setup a specific dependency
	 */
	const setupDependency = async (toolName: string) => {
		log.info(`Starting setup for ${toolName}`, "Dependencies");

		try {
			await invoke("setup_dependency", {
				toolName,
				installPath: toolsDirectory,
			});
			// Re-check after setup
			await checkDependencies();
			log.info(`Setup complete for ${toolName}`, "Dependencies");
		} catch (error) {
			log.error(`Failed to setup ${toolName}`, "Dependencies", error);
			throw error;
		}
	};

	/**
	 * Get setup progress for a specific tool
	 */
	const getToolProgress = (toolName: string): SetupProgress | undefined => {
		return state.setupProgress.get(toolName);
	};

	/**
	 * Check if any tool is currently being set up
	 */
	const isSettingUp = (): boolean => {
		for (const progress of state.setupProgress.values()) {
			if (
				progress.stage === "downloading" ||
				progress.stage === "building" ||
				progress.stage === "checking"
			) {
				return true;
			}
		}
		return false;
	};

	return {
		...state,
		checkDependencies,
		setupAllDependencies,
		setupDependency,
		getToolProgress,
		isSettingUp: isSettingUp(),
	};
}
