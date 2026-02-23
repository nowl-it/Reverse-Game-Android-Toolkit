"use client";

import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
	Command,
	CommandEmpty,
	CommandGroup,
	CommandInput,
	CommandItem,
	CommandList,
	CommandSeparator,
} from "@/components/ui/command";
import { Popover, PopoverContent, PopoverTrigger } from "@/components/ui/popover";
import { cn } from "@/lib/utils";
import { useGameStore } from "@/store/game";
import { Check, ChevronsUpDown, Download, FileUp, Gamepad2, Plus, Settings } from "lucide-react";
import { useRouter } from "next/navigation";
import * as React from "react";
import { toast } from "sonner";

export function GameSelector() {
	const router = useRouter();
	const [open, setOpen] = React.useState(false);

	const {
		games,
		activeGameId,
		setActiveGame,
		fetchGames,
		fetchActiveGame,
		exportProfileToFile,
		importProfileFromFile,
	} = useGameStore();

	React.useEffect(() => {
		fetchGames();
		fetchActiveGame();
	}, [fetchGames, fetchActiveGame]);

	const activeGame = games.find((game) => game.id === activeGameId);

	const handleEditProfile = (id: string, e: React.MouseEvent) => {
		e.stopPropagation();
		setOpen(false);
		router.push(`/profile/new?edit=${encodeURIComponent(id)}`);
	};

	const handleCreateProfile = () => {
		setOpen(false);
		router.push("/profile/new");
	};

	const handleExportProfile = async (id: string, e: React.MouseEvent) => {
		e.stopPropagation();
		try {
			const saved = await exportProfileToFile(id);
			if (saved) {
				toast.success("Profile exported to file");
			}
		} catch (error) {
			toast.error("Failed to export profile: " + String(error));
		}
	};

	const handleImportProfile = async () => {
		setOpen(false);
		try {
			const config = await importProfileFromFile();
			if (config) {
				toast.success(`Profile "${config.name}" imported!`);
			}
		} catch (error) {
			toast.error("Failed to import profile: " + String(error));
		}
	};

	return (
		<Popover open={open} onOpenChange={setOpen}>
			<PopoverTrigger asChild>
				<Button
					variant="outline"
					role="combobox"
					aria-expanded={open}
					className="w-full justify-between"
				>
					<div className="flex items-center gap-2 truncate">
						<Gamepad2 className="size-4 shrink-0" />
						<span className="truncate">{activeGame ? activeGame.name : "Select game..."}</span>
					</div>
					<ChevronsUpDown className="ml-2 size-4 shrink-0 opacity-50" />
				</Button>
			</PopoverTrigger>
			<PopoverContent className="w-[260px] p-0">
				<Command>
					<CommandInput placeholder="Search game..." />
					<CommandList>
						<CommandEmpty>No game found.</CommandEmpty>
						<CommandGroup heading="Games">
							{games.map((game) => (
								<CommandItem
									key={game.id}
									value={game.name}
									onSelect={() => {
										setActiveGame(game.id);
										setOpen(false);
									}}
									className="group flex items-center justify-between"
								>
									<div className="flex items-center gap-1.5">
										<Check
											className={cn(
												"mr-1 size-4",
												activeGameId === game.id ? "opacity-100" : "opacity-0",
											)}
										/>
										<span>{game.name}</span>
										{game.is_builtin && (
											<Badge variant="secondary" className="h-4 px-1 py-0 text-[10px]">
												Built-in
											</Badge>
										)}
									</div>
									<div className="flex items-center gap-0.5">
										{!game.is_builtin && (
											<>
												<Button
													variant="ghost"
													size="icon"
													className="size-6 opacity-0 transition-opacity group-hover:opacity-100"
													onClick={(e) => handleExportProfile(game.id, e)}
													title="Export profile"
												>
													<Download className="size-3" />
												</Button>
												<Button
													variant="ghost"
													size="icon"
													className="size-6 opacity-0 transition-opacity group-hover:opacity-100"
													onClick={(e) => handleEditProfile(game.id, e)}
													title="Edit profile"
												>
													<Settings className="size-3" />
												</Button>
											</>
										)}
									</div>
								</CommandItem>
							))}
						</CommandGroup>
						<CommandSeparator />
						<CommandGroup>
							<CommandItem onSelect={handleCreateProfile}>
								<Plus className="mr-2 size-4" />
								Create Profile
							</CommandItem>
							<CommandItem onSelect={handleImportProfile}>
								<FileUp className="mr-2 size-4" />
								Import from File
							</CommandItem>
						</CommandGroup>
					</CommandList>
				</Command>
			</PopoverContent>
		</Popover>
	);
}
