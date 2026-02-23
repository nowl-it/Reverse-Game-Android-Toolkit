"use client";

import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { ScrollArea } from "@/components/ui/scroll-area";
import { Separator } from "@/components/ui/separator";
import { useGameStore } from "@/store/game";
import { ChevronRight, Crown, FileUp, Gamepad2, Loader2, Plus, Sparkles } from "lucide-react";
import Image from "next/image";
import { useRouter } from "next/navigation";
import * as React from "react";
import { toast } from "sonner";

export default function HomePage() {
	const router = useRouter();
	const {
		games,
		hasSelectedGame,
		_hydrated,
		fetchGames,
		setActiveGame,
		importProfileFromFile,
		_hydrate,
	} = useGameStore();

	const [selecting, setSelecting] = React.useState<string | null>(null);

	// Hydrate persisted state from Tauri store
	React.useEffect(() => {
		_hydrate();
	}, [_hydrate]);

	React.useEffect(() => {
		fetchGames();
	}, [fetchGames]);

	// If user already selected a game previously, redirect to toolkit
	React.useEffect(() => {
		if (_hydrated && hasSelectedGame) {
			router.replace("/install");
		}
	}, [_hydrated, hasSelectedGame, router]);

	const handleSelectGame = async (gameId: string) => {
		setSelecting(gameId);
		try {
			await setActiveGame(gameId);
			router.replace("/install");
		} catch (error) {
			toast.error("Failed to select game: " + String(error));
			setSelecting(null);
		}
	};

	const handleImportProfile = async () => {
		try {
			const config = await importProfileFromFile();
			if (config) {
				toast.success(`Profile "${config.name}" imported!`);
				await handleSelectGame(config.id);
			}
		} catch (error) {
			toast.error("Failed to import: " + String(error));
		}
	};

	const handleCreateProfile = () => {
		router.push("/profile/new");
	};

	// Show nothing while hydrating or if already selected (will redirect)
	if (!_hydrated || hasSelectedGame) {
		return (
			<div className="flex h-screen items-center justify-center bg-background">
				<Loader2 className="size-8 animate-spin text-muted-foreground" />
			</div>
		);
	}

	const builtinGames = games.filter((g) => g.is_builtin);
	const customGames = games.filter((g) => !g.is_builtin);

	return (
		<div className="relative flex h-screen items-center justify-center overflow-hidden bg-background">
			{/* Animated gradient background */}
			<div className="pointer-events-none absolute inset-0">
				<div className="absolute -left-1/4 -top-1/4 h-[600px] w-[600px] rounded-full bg-primary/5 blur-3xl animate-pulse" />
				<div className="absolute -bottom-1/4 -right-1/4 h-[500px] w-[500px] rounded-full bg-chart-1/5 blur-3xl animate-pulse [animation-delay:1s]" />
				<div className="absolute left-1/2 top-1/2 h-[400px] w-[400px] -translate-x-1/2 -translate-y-1/2 rounded-full bg-chart-4/3 blur-3xl animate-pulse [animation-delay:2s]" />
			</div>

			{/* Main content */}
			<div className="relative z-10 flex w-full max-w-2xl flex-col items-center gap-8 px-6">
				{/* Header */}
				<div className="flex flex-col items-center gap-4 text-center">
					<div className="flex size-20 items-center justify-center overflow-hidden rounded-2xl border bg-card shadow-xl">
						<Image
							className="size-full"
							src="/favicon.ico"
							alt="GameForge Toolkit"
							width={80}
							height={80}
						/>
					</div>
					<div>
						<h1 className="text-3xl font-bold tracking-tight">GameForge Toolkit</h1>
						<p className="mt-1 text-muted-foreground">Select a game profile to get started</p>
					</div>
				</div>

				{/* Profile cards container */}
				<div className="w-full space-y-4">
					{/* Existing profiles */}
					{games.length > 0 && (
						<div className="rounded-xl border bg-card/80 shadow-lg backdrop-blur-sm">
							<div className="flex items-center gap-2 border-b px-5 py-3">
								<Gamepad2 className="size-4 text-primary" />
								<span className="text-sm font-semibold">Game Profiles</span>
								<Badge variant="secondary" className="ml-auto text-xs">
									{games.length}
								</Badge>
							</div>
							<ScrollArea className="max-h-[280px]">
								<div className="p-2">
									{builtinGames.length > 0 && (
										<>
											{builtinGames.map((game) => (
												<button
													key={game.id}
													type="button"
													onClick={() => handleSelectGame(game.id)}
													disabled={selecting !== null}
													className="group flex w-full items-center gap-4 rounded-lg px-4 py-3 text-left transition-all hover:bg-accent/50 disabled:opacity-50"
												>
													<div className="flex size-10 shrink-0 items-center justify-center rounded-lg bg-primary/10 text-primary transition-colors group-hover:bg-primary/20">
														<Crown className="size-5" />
													</div>
													<div className="flex-1 min-w-0">
														<div className="flex items-center gap-2">
															<span className="font-semibold truncate">{game.name}</span>
															<Badge
																variant="outline"
																className="shrink-0 text-[10px] px-1.5 py-0 h-4 border-primary/30 text-primary"
															>
																Built-in
															</Badge>
														</div>
														<span className="text-xs text-muted-foreground">
															Pre-configured profile
														</span>
													</div>
													{selecting === game.id ? (
														<Loader2 className="size-4 shrink-0 animate-spin text-primary" />
													) : (
														<ChevronRight className="size-4 shrink-0 text-muted-foreground opacity-0 transition-all group-hover:translate-x-0.5 group-hover:opacity-100" />
													)}
												</button>
											))}
										</>
									)}
									{customGames.length > 0 && (
										<>
											{builtinGames.length > 0 && <Separator className="my-1" />}
											{customGames.map((game) => (
												<button
													key={game.id}
													type="button"
													onClick={() => handleSelectGame(game.id)}
													disabled={selecting !== null}
													className="group flex w-full items-center gap-4 rounded-lg px-4 py-3 text-left transition-all hover:bg-accent/50 disabled:opacity-50"
												>
													<div className="flex size-10 shrink-0 items-center justify-center rounded-lg bg-muted text-muted-foreground transition-colors group-hover:bg-accent">
														<Gamepad2 className="size-5" />
													</div>
													<div className="flex-1 min-w-0">
														<span className="font-semibold truncate block">{game.name}</span>
														<span className="text-xs text-muted-foreground">Custom profile</span>
													</div>
													{selecting === game.id ? (
														<Loader2 className="size-4 shrink-0 animate-spin text-primary" />
													) : (
														<ChevronRight className="size-4 shrink-0 text-muted-foreground opacity-0 transition-all group-hover:translate-x-0.5 group-hover:opacity-100" />
													)}
												</button>
											))}
										</>
									)}
								</div>
							</ScrollArea>
						</div>
					)}

					{/* Create new profile */}
					<button
						type="button"
						onClick={handleCreateProfile}
						className="group flex w-full items-center gap-4 rounded-xl border border-dashed border-primary/30 bg-card/50 px-5 py-4 text-left shadow-md backdrop-blur-sm transition-all hover:border-primary/60 hover:bg-card/80 hover:shadow-lg"
					>
						<div className="flex size-10 shrink-0 items-center justify-center rounded-lg bg-primary/10 text-primary transition-colors group-hover:bg-primary/20">
							<Plus className="size-5" />
						</div>
						<div className="flex-1">
							<span className="font-semibold">Create New Profile</span>
							<span className="block text-xs text-muted-foreground">
								Set up a custom game with your own API keys and config
							</span>
						</div>
						<Sparkles className="size-4 shrink-0 text-primary opacity-0 transition-opacity group-hover:opacity-100" />
					</button>
				</div>

				{/* Footer actions */}
				<div className="flex items-center gap-3">
					<Button
						variant="ghost"
						size="sm"
						className="text-xs text-muted-foreground"
						onClick={handleImportProfile}
					>
						<FileUp className="mr-1.5 size-3" />
						Import from File
					</Button>
				</div>
			</div>
		</div>
	);
}
