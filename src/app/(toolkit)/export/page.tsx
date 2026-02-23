"use client";

import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import { ArrowRight, FolderOpen, Image as ImageIcon, Loader2 } from "lucide-react";
import { useCallback, useMemo, useState } from "react";
import { toast } from "sonner";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { Separator } from "@/components/ui/separator";
import { useHeroes } from "@/hooks/useHeroes";
import { useTranslation } from "@/hooks/useTranslation";
import { useProjectStore } from "@/store/project/store";
import { log } from "@/utils/logger";

type BulkExportSkinPayload = {
	skin_id: string;
	color_id?: string;
	image_data: string;
};

type BulkExportHeroPayload = {
	id: string;
	name: string;
	avatar?: string;
	skins?: BulkExportSkinPayload[];
};

export default function ExportPage() {
	const { t } = useTranslation();
	const { path: projectPath, setPath, getCachedHero } = useProjectStore();
	const {
		heroes,
		loading: heroesLoading,
		loadHeroAvatar,
		loadHeroSkin,
		loadHeroSkinColor,
		discoverHeroSkins,
	} = useHeroes();

	const [exportPath, setExportPath] = useState<string | null>(null);
	const [isSelectingProject, setIsSelectingProject] = useState(false);
	const [isSelectingExportPath, setIsSelectingExportPath] = useState(false);
	const [isExporting, setIsExporting] = useState(false);
	const [isExportingAll, setIsExportingAll] = useState(false);

	const hasProject = useMemo(() => !!projectPath, [projectPath]);

	const handleSelectProject = useCallback(async () => {
		if (isSelectingProject) return;

		setIsSelectingProject(true);
		try {
			const selected = await invoke<string | null>("select_project_folder");
			if (!selected) {
				return;
			}
			setPath(selected);
		} catch (error) {
			log.error("Failed to select project folder", "ExportPage", { error });
			toast.error(t("pages.toolkit.export.toast.selectProjectFailed"));
		} finally {
			setIsSelectingProject(false);
		}
	}, [isSelectingProject, setPath, t]);

	const handleSelectExportPath = useCallback(async () => {
		if (isSelectingExportPath) return;

		setIsSelectingExportPath(true);
		try {
			const saveTo = await open({
				title: t("pages.toolkit.export.dialog.selectExportPath"),
				directory: true,
				multiple: false,
			});

			if (!saveTo) {
				return;
			}

			setExportPath(saveTo);
		} catch (error) {
			log.error("Failed to select export folder", "ExportPage", { error });
			toast.error(t("pages.toolkit.export.toast.selectExportFailed"));
		} finally {
			setIsSelectingExportPath(false);
		}
	}, [isSelectingExportPath, t]);

	const buildExportPayload = useCallback(async (): Promise<BulkExportHeroPayload[]> => {
		if (!projectPath) {
			throw new Error("No project selected");
		}

		if (!heroes || heroes.length === 0) {
			throw new Error(t("pages.toolkit.export.toast.noHeroes"));
		}

		const payload: BulkExportHeroPayload[] = [];

		for (const hero of heroes) {
			// Ensure default avatar is loaded
			if (!hero.avatar) {
				try {
					await loadHeroAvatar(hero.id, true);
				} catch (error) {
					log.hero.error(hero.id, "Failed to load default avatar for export", error);
				}
			}

			const latestHero = getCachedHero(hero.id) ?? hero;
			const skinsPayload: BulkExportSkinPayload[] = [];

			// Ensure we have up-to-date skins info
			let skins = latestHero.skins;
			if (!skins || skins.length === 0) {
				try {
					skins = await discoverHeroSkins(latestHero, projectPath);
				} catch (error) {
					log.hero.error(hero.id, "Failed to discover skins for export", error);
				}
			}

			if (skins && skins.length > 0) {
				for (const skin of skins) {
					// Multi-color skins
					if (skin.colors && skin.colors.length > 0) {
						for (const colorId of skin.colors) {
							try {
								await loadHeroSkinColor(hero.id, skin.id, colorId);
								const updatedHero = getCachedHero(hero.id) ?? latestHero;

								if (updatedHero.avatar) {
									skinsPayload.push({
										skin_id: skin.id,
										color_id: colorId,
										image_data: updatedHero.avatar,
									});
								}
							} catch (error) {
								log.hero.error(
									hero.id,
									`Failed to load skin image for export: skin=${skin.id}, color=${colorId}`,
									error,
								);
							}
						}
					} else {
						// Single skin without colors
						try {
							await loadHeroSkin(hero.id, skin.id);
							const updatedHero = getCachedHero(hero.id) ?? latestHero;

							if (updatedHero.avatar) {
								skinsPayload.push({
									skin_id: skin.id,
									image_data: updatedHero.avatar,
								});
							}
						} catch (error) {
							log.hero.error(
								hero.id,
								`Failed to load skin image for export: skin=${skin.id}`,
								error,
							);
						}
					}
				}
			}

			payload.push({
				id: latestHero.id,
				name: latestHero.name,
				avatar: latestHero.avatar,
				skins: skinsPayload.length > 0 ? skinsPayload : undefined,
			});
		}

		return payload;
	}, [
		projectPath,
		heroes,
		loadHeroAvatar,
		getCachedHero,
		discoverHeroSkins,
		loadHeroSkin,
		t,
		loadHeroSkinColor,
	]);

	const handleExportAll = useCallback(async () => {
		if (!hasProject) {
			toast.warning(t("pages.toolkit.export.toast.noProject"));
			return;
		}

		if (!exportPath) {
			toast.warning(t("pages.toolkit.export.toast.noExportPath"));
			return;
		}

		if (heroesLoading) {
			toast.info(t("pages.toolkit.export.toast.loadingHeroes"));
			return;
		}

		setIsExporting(true);
		toast.info(t("pages.toolkit.export.toast.exportStarted"));

		try {
			const heroesPayload = await buildExportPayload();

			if (heroesPayload.length === 0) {
				toast.warning(t("pages.toolkit.export.toast.noHeroes"));
				setIsExporting(false);
				return;
			}

			const exportedPaths = await invoke<string[]>("export_heroes_bulk", {
				heroes: heroesPayload,
				outputDir: exportPath,
				includeAvatars: true,
				includeSkins: true,
			});

			toast.success(t("pages.toolkit.export.toast.exportSuccess"), {
				description: t("pages.toolkit.export.toast.exportSummary", {
					count: exportedPaths.length,
					path: exportPath,
				}),
				duration: 6000,
			});
		} catch (error) {
			log.error("Failed to export heroes bulk", "ExportPage", { error });
			toast.error(t("pages.toolkit.export.toast.exportFailed"), {
				description: error instanceof Error ? error.message : String(error),
				duration: 6000,
			});
		} finally {
			setIsExporting(false);
		}
	}, [buildExportPayload, exportPath, hasProject, heroesLoading, t]);

	const handleExportAllImages = useCallback(async () => {
		if (!hasProject) {
			toast.warning(t("pages.toolkit.export.toast.noProject"));
			return;
		}

		if (!exportPath) {
			toast.warning(t("pages.toolkit.export.toast.noExportPath"));
			return;
		}

		setIsExportingAll(true);
		toast.info(t("pages.toolkit.export.toast.exportAllStarted"));

		try {
			const exportedPaths = await invoke<string[]>("export_all_images", {
				projectRoot: projectPath,
				outputDir: exportPath,
			});

			toast.success(t("pages.toolkit.export.toast.exportAllSuccess"), {
				description: t("pages.toolkit.export.toast.exportSummary", {
					count: exportedPaths.length,
					path: exportPath,
				}),
				duration: 8000,
			});
		} catch (error) {
			log.error("Failed to export all images", "ExportPage", { error });
			toast.error(t("pages.toolkit.export.toast.exportAllFailed"), {
				description: error instanceof Error ? error.message : String(error),
				duration: 8000,
			});
		} finally {
			setIsExportingAll(false);
		}
	}, [exportPath, hasProject, projectPath, t]);

	return (
		<div className="animate-in fade-in slide-in-from-bottom-4 space-y-6 duration-500">
			<div className="flex items-end justify-between">
				<div>
					<h2 className="text-3xl font-bold tracking-tight">{t("pages.toolkit.export.title")}</h2>
					<p className="text-muted-foreground mt-2 text-lg">
						{t("pages.toolkit.export.description")}
					</p>
				</div>
				<Badge variant="outline" className="h-fit gap-1 px-3 py-1">
					<ImageIcon className="size-3" />
					{t("pages.toolkit.export.badge")}
				</Badge>
			</div>

			<Separator />

			<div className="grid gap-6 md:grid-cols-2">
				<Card>
					<CardHeader>
						<CardTitle>{t("pages.toolkit.export.projectTitle")}</CardTitle>
						<CardDescription>{t("pages.toolkit.export.projectDesc")}</CardDescription>
					</CardHeader>
					<CardContent className="space-y-4">
						<div
							className={`rounded-lg border-2 border-dashed p-6 transition-colors ${
								hasProject
									? "border-primary/20 bg-primary/5"
									: "hover:border-primary/50 hover:bg-muted/50 border-muted-foreground/25"
							}`}
						>
							<div className="flex flex-col items-center justify-center gap-3 text-center">
								<div className="bg-background rounded-full p-3 shadow-sm">
									<FolderOpen className="text-muted-foreground size-6" />
								</div>
								<div className="space-y-1">
									<p className="text-sm font-medium">
										{hasProject
											? projectPath.split("/").pop()
											: t("pages.toolkit.export.notSelectedProject")}
									</p>
									<p className="text-muted-foreground text-xs">
										{hasProject ? projectPath : t("pages.toolkit.export.selectProjectDesc")}
									</p>
								</div>
								<Button
									variant={hasProject ? "secondary" : "outline"}
									size="sm"
									onClick={handleSelectProject}
									disabled={isSelectingProject}
									className="mt-2"
								>
									{isSelectingProject ? (
										<>
											<Loader2 className="mr-2 size-4 animate-spin" />
											{t("pages.toolkit.export.selectingProject")}
										</>
									) : hasProject ? (
										t("pages.toolkit.export.changeProject")
									) : (
										t("pages.toolkit.export.selectProject")
									)}
								</Button>
							</div>
						</div>
						<p className="text-muted-foreground text-xs">{t("pages.toolkit.export.projectHint")}</p>
					</CardContent>
				</Card>

				<Card>
					<CardHeader>
						<CardTitle>{t("pages.toolkit.export.exportTitle")}</CardTitle>
						<CardDescription>{t("pages.toolkit.export.exportDesc")}</CardDescription>
					</CardHeader>
					<CardContent className="space-y-4">
						<div
							className={`rounded-lg border-2 border-dashed p-6 transition-colors ${
								exportPath
									? "border-primary/20 bg-primary/5"
									: "hover:border-primary/50 hover:bg-muted/50 border-muted-foreground/25"
							}`}
						>
							<div className="flex flex-col items-center justify-center gap-3 text-center">
								<div className="bg-background rounded-full p-3 shadow-sm">
									<FolderOpen className="text-muted-foreground size-6" />
								</div>
								<div className="space-y-1">
									<p className="text-sm font-medium">
										{exportPath
											? exportPath.split("/").pop()
											: t("pages.toolkit.export.notSelectedExportFolder")}
									</p>
									<p className="text-muted-foreground text-xs">
										{exportPath || t("pages.toolkit.export.selectExportFolderDesc")}
									</p>
								</div>
								<Button
									variant={exportPath ? "secondary" : "outline"}
									size="sm"
									onClick={handleSelectExportPath}
									disabled={isSelectingExportPath}
									className="mt-2"
								>
									{isSelectingExportPath
										? t("pages.toolkit.export.selectingExportFolder")
										: exportPath
											? t("pages.toolkit.export.changeExportFolder")
											: t("pages.toolkit.export.selectExportFolder")}
								</Button>
							</div>
						</div>

						<div className="flex flex-col items-end gap-2 pt-2">
							<div className="flex flex-wrap justify-end gap-2">
								<Button
									variant="outline"
									size="sm"
									onClick={handleExportAllImages}
									disabled={isExportingAll || !hasProject || !exportPath}
									className="min-w-[220px]"
								>
									{isExportingAll ? (
										<>
											<Loader2 className="mr-2 size-4 animate-spin" />
											{t("pages.toolkit.export.exportingAll")}
										</>
									) : (
										<>
											{t("pages.toolkit.export.startExportAll")}
											<ArrowRight className="ml-2 size-4" />
										</>
									)}
								</Button>
								<Button
									size="sm"
									onClick={handleExportAll}
									disabled={isExporting || !hasProject || !exportPath}
									className="min-w-[220px]"
								>
									{isExporting ? (
										<>
											<Loader2 className="mr-2 size-4 animate-spin" />
											{t("pages.toolkit.export.exporting")}
										</>
									) : (
										<>
											{t("pages.toolkit.export.startExport")}
											<ArrowRight className="ml-2 size-4" />
										</>
									)}
								</Button>
							</div>
						</div>

						<p className="text-muted-foreground text-xs">{t("pages.toolkit.export.exportHint")}</p>
					</CardContent>
				</Card>
			</div>
		</div>
	);
}
