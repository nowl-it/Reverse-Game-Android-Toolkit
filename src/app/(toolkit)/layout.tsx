"use client";

import { GameSelector } from "@/components/game-selector";
import { Button } from "@/components/ui/button";
import {
	DropdownMenu,
	DropdownMenuContent,
	DropdownMenuItem,
	DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import {
	ResizableHandle,
	ResizablePanel,
	ResizablePanelGroup,
} from "@/components/ui/resizable";
import { ScrollArea } from "@/components/ui/scroll-area";
import { Separator } from "@/components/ui/separator";
import { useTranslation } from "@/hooks/useTranslation";
import { cn } from "@/lib/utils";
import { useGameStore } from "@/store/game";
import {
	Check,
	Download,
	FileCode,
	FileText,
	GitCompare,
	Globe,
	Languages,
	Loader2,
	LogOut,
	Menu,
	RefreshCw,
	Settings2,
} from "lucide-react";
import Image from "next/image";
import Link from "next/link";
import { usePathname, useRouter } from "next/navigation";
import * as React from "react";

export default function ToolkitLayout({
	children,
}: {
	children: React.ReactNode;
}) {
	const { t, language, changeLanguage } = useTranslation();
	const pathname = usePathname();
	const router = useRouter();
	const { hasSelectedGame, _hydrated, _hydrate, clearActiveGame } =
		useGameStore();

	// Hydrate persisted state
	React.useEffect(() => {
		_hydrate();
	}, [_hydrate]);

	// Guard: redirect to landing if no game selected
	React.useEffect(() => {
		if (_hydrated && !hasSelectedGame) {
			router.replace("/");
		}
	}, [_hydrated, hasSelectedGame, router]);

	// Show loading while hydrating
	if (!_hydrated || !hasSelectedGame) {
		return (
			<div className="flex h-screen items-center justify-center bg-background">
				<Loader2 className="size-8 animate-spin text-muted-foreground" />
			</div>
		);
	}

	const NavigateMap = [
		{
			href: "/install",
			icon: Download,
			title: t("pages.toolkit.sidebar.install"),
			description: t("pages.toolkit.sidebar.installDesc"),
		},
		{
			href: "/convert",
			icon: RefreshCw,
			title: t("pages.toolkit.sidebar.convert"),
			description: t("pages.toolkit.sidebar.convertDesc"),
		},
		{
			href: "/compare",
			icon: GitCompare,
			title: "Compare Versions",
			description: "Compare two Unity project versions",
		},
		{
			href: "/il2cpp-dumper",
			icon: FileCode,
			title: "IL2CPP Dumper",
			description: "Dump IL2CPP metadata",
		},
		{
			href: "/proxy",
			icon: Globe,
			title: "MITM Proxy",
			description: "Intercept HTTP/HTTPS traffic",
		},
		{
			href: "/config-files",
			icon: FileText,
			title: "Config Files",
			description: "View game XML configuration files",
		},
		{
			href: "/profile-settings",
			icon: Settings2,
			title: "Profile Settings",
			description: "AES key, API headers, CDN config",
		},
	];

	return (
		<ResizablePanelGroup
			direction="horizontal"
			className="bg-background text-foreground h-screen! max-h-screen"
		>
			{/* Sidebar Navigation */}
			<ResizablePanel
				defaultSize={15}
				className="bg-card hidden flex-col border-r md:flex"
			>
				<div className="border-b p-6">
					<div className="mb-1 flex items-center gap-3">
						<div className="bg-primary text-primary-foreground flex size-14 items-center justify-center overflow-hidden rounded-lg shadow-sm">
							<Image
								className="size-full"
								src="/favicon.ico"
								alt={t("pages.toolkit.sidebar.appTitle")}
								width={56}
								height={56}
							/>
						</div>
						<div>
							<span className="text-lg font-bold tracking-tight">
								{t("pages.toolkit.sidebar.appTitle")}
							</span>
							<p className="text-muted-foreground text-xs font-medium">
								{t("pages.toolkit.sidebar.appSubtitle")}
							</p>
						</div>
					</div>
				</div>

				<ScrollArea className="flex-1 px-4 py-6">
					<nav className="space-y-2">
						{NavigateMap.map((item) => (
							<Link
								key={item.href}
								href={item.href}
								className={cn(
									"flex w-full items-center gap-4 rounded-lg px-4 py-2 transition-colors",
									pathname.includes(item.href)
										? "bg-secondary text-secondary-foreground"
										: "hover:bg-accent hover:text-accent-foreground",
								)}
							>
								<div
									className={cn(
										"flex size-8 items-center justify-center rounded-md transition-colors",
										pathname.includes(item.href)
											? "bg-background shadow-sm"
											: "bg-muted/50",
									)}
								>
									<item.icon className="size-4" />
								</div>
								<div className="flex flex-col items-start text-sm">
									<span className="font-semibold">
										{item.title}
									</span>
									<span className="text-muted-foreground text-xs font-normal">
										{item.description}
									</span>
								</div>
							</Link>
						))}
					</nav>
				</ScrollArea>

				<div className="bg-muted/10 space-y-3 border-t p-4">
					{/* Game Selector */}
					<GameSelector />
					<Button
						variant="ghost"
						size="sm"
						className="w-full justify-start gap-2 text-muted-foreground hover:text-foreground"
						onClick={async () => {
							await clearActiveGame();
							router.replace("/");
						}}
					>
						<LogOut className="size-4" />
						Switch Game
					</Button>

					<Separator />

					{/* Language Switcher */}
					<DropdownMenu>
						<DropdownMenuTrigger asChild>
							<Button
								variant="outline"
								className="w-full justify-start gap-2"
								size="sm"
							>
								<Languages className="size-4" />
								<span className="flex-1 text-left">
									{language === "vi"
										? "Tiếng Việt"
										: "English"}
								</span>
							</Button>
						</DropdownMenuTrigger>
						<DropdownMenuContent align="end" className="w-60">
							<DropdownMenuItem
								onClick={() => changeLanguage("vi")}
								className="flex items-center justify-between"
							>
								<span>Tiếng Việt</span>
								{language === "vi" && (
									<Check className="size-4" />
								)}
							</DropdownMenuItem>
							<DropdownMenuItem
								onClick={() => changeLanguage("en")}
								className="flex items-center justify-between"
							>
								<span>English</span>
								{language === "en" && (
									<Check className="size-4" />
								)}
							</DropdownMenuItem>
						</DropdownMenuContent>
					</DropdownMenu>

					<Separator />

					{/* System Status */}
					<div className="bg-background flex items-center gap-3 rounded-lg border p-3 shadow-sm">
						<div className="relative">
							<div className="size-2.5 rounded-full bg-emerald-500" />
							<div className="absolute -inset-0.5 animate-pulse rounded-full bg-emerald-500 opacity-30" />
						</div>
						<div className="flex flex-col">
							<span className="text-xs font-medium">
								{t("pages.toolkit.sidebar.systemReady")}
							</span>
							<span className="text-muted-foreground text-[10px]">
								v{process.env.APP_VERSION}
							</span>
						</div>
					</div>
				</div>
			</ResizablePanel>
			<ResizableHandle withHandle className="hidden md:flex" />
			{/* Main Content Area */}
			<ResizablePanel className="bg-muted/5 flex flex-col">
				<div className="bg-background flex h-14 items-center gap-4 border-b px-4 md:hidden">
					<DropdownMenu>
						<DropdownMenuTrigger asChild>
							<Button
								variant="outline"
								size="icon"
								className="size-8 shrink-0"
							>
								<Menu className="size-4" />
								<span className="sr-only">Toggle navigate</span>
							</Button>
						</DropdownMenuTrigger>
						<DropdownMenuContent align="start" className="w-56">
							{NavigateMap.map((item) => (
								<DropdownMenuItem key={item.href} asChild>
									<Link
										href={item.href}
										className="cursor-pointer"
									>
										<item.icon className="mr-2 size-4" />
										<span>{item.title}</span>
									</Link>
								</DropdownMenuItem>
							))}
						</DropdownMenuContent>
					</DropdownMenu>
					<span className="truncate font-semibold">
						{t("pages.toolkit.sidebar.appTitle")}
					</span>
				</div>
				<ScrollArea className="h-screen w-full flex-1">
					<main className="container mx-auto">{children}</main>
				</ScrollArea>
			</ResizablePanel>
		</ResizablePanelGroup>
	);
}
