"use client";

import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
	Card,
	CardContent,
	CardDescription,
	CardHeader,
	CardTitle,
} from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Separator } from "@/components/ui/separator";
import { useGameStore, type GameProfileConfig } from "@/store/game";
import {
	AlertCircle,
	Key,
	Loader2,
	Plus,
	Save,
	Settings2,
	Trash2,
} from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { toast } from "sonner";

interface EnvEntry {
	key: string;
	value: string;
}

export default function ProfileSettingsPage() {
	const { activeGameId, games, getProfileConfig, saveProfile, fetchGames } =
		useGameStore();

	const activeGame = games.find((g) => g.id === activeGameId);
	const isBuiltin = activeGame?.is_builtin ?? false;

	const [loading, setLoading] = useState(true);
	const [saving, setSaving] = useState(false);
	const [config, setConfig] = useState<GameProfileConfig | null>(null);

	// Form state
	const [aesKey, setAesKey] = useState("");
	const [cdnRegex, setCdnRegex] = useState("");
	const [headers, setHeaders] = useState<EnvEntry[]>([]);
	const [customVars, setCustomVars] = useState<EnvEntry[]>([]);

	const loadConfig = useCallback(async () => {
		if (!activeGameId) return;
		setLoading(true);
		try {
			const cfg = await getProfileConfig(activeGameId);
			setConfig(cfg);
			setAesKey(cfg.aes_key || "");
			setCdnRegex(cfg.cdn_regex || "");

			// Convert api_headers to entries
			const headerEntries = Object.entries(cfg.api_headers || {}).map(
				([key, value]) => ({ key, value }),
			);
			setHeaders(
				headerEntries.length > 0
					? headerEntries
					: [{ key: "", value: "" }],
			);
		} catch {
			// Built-in profiles may not have editable config
			setConfig(null);
		} finally {
			setLoading(false);
		}
	}, [activeGameId, getProfileConfig]);

	useEffect(() => {
		loadConfig();
	}, [loadConfig]);

	const handleSave = async () => {
		if (!config) return;
		setSaving(true);
		try {
			// Build api_headers from entries
			const apiHeaders: Record<string, string> = {};
			for (const h of headers) {
				if (h.key.trim()) {
					apiHeaders[h.key.trim()] = h.value;
				}
			}

			const updatedConfig: GameProfileConfig = {
				...config,
				aes_key: aesKey.trim() || undefined,
				cdn_regex: cdnRegex,
				api_headers: apiHeaders,
			};

			await saveProfile(updatedConfig);
			await fetchGames();
			toast.success("Profile settings saved");
		} catch (error) {
			toast.error("Failed to save: " + String(error));
		} finally {
			setSaving(false);
		}
	};

	// Header management
	const addHeader = () =>
		setHeaders((prev) => [...prev, { key: "", value: "" }]);
	const removeHeader = (idx: number) =>
		setHeaders((prev) => prev.filter((_, i) => i !== idx));
	const updateHeader = (idx: number, field: "key" | "value", val: string) =>
		setHeaders((prev) =>
			prev.map((h, i) => (i === idx ? { ...h, [field]: val } : h)),
		);

	if (loading) {
		return (
			<div className="flex h-[60vh] items-center justify-center">
				<Loader2 className="size-8 animate-spin text-muted-foreground" />
			</div>
		);
	}

	if (!activeGame) {
		return (
			<div className="flex h-[60vh] flex-col items-center justify-center gap-3 text-muted-foreground">
				<AlertCircle className="size-10" />
				<p>No game profile selected</p>
			</div>
		);
	}

	if (isBuiltin && !config) {
		return (
			<div className="animate-in fade-in slide-in-from-bottom-4 space-y-6 pt-6 duration-500">
				<div className="flex items-end justify-between">
					<div>
						<h2 className="text-3xl font-bold tracking-tight">
							Profile Settings
						</h2>
						<p className="text-muted-foreground mt-2 text-lg">
							Environment variables for{" "}
							<span className="font-semibold text-foreground">
								{activeGame.name}
							</span>
						</p>
					</div>
					<Badge variant="outline" className="h-fit gap-1 px-3 py-1">
						<Settings2 className="size-3" />
						Built-in
					</Badge>
				</div>
				<Separator />
				<Card className="border-amber-500/20 bg-amber-500/5">
					<CardContent className="flex items-center gap-3 p-5">
						<AlertCircle className="size-5 shrink-0 text-amber-500" />
						<p className="text-sm">
							Built-in profiles have pre-configured settings that
							cannot be edited. Create a custom profile to
							configure your own environment variables.
						</p>
					</CardContent>
				</Card>
			</div>
		);
	}

	return (
		<div className="animate-in fade-in slide-in-from-bottom-4 space-y-6 pt-6 duration-500">
			{/* Header */}
			<div className="flex items-end justify-between">
				<div>
					<h2 className="text-3xl font-bold tracking-tight">
						Profile Settings
					</h2>
					<p className="text-muted-foreground mt-2 text-lg">
						Environment variables for{" "}
						<span className="font-semibold text-foreground">
							{activeGame.name}
						</span>
					</p>
				</div>
				<Badge variant="outline" className="h-fit gap-1 px-3 py-1">
					<Settings2 className="size-3" />
					Configuration
				</Badge>
			</div>
			<Separator />

			<div className="grid gap-6">
				{/* AES Key */}
				<Card>
					<CardHeader>
						<CardTitle className="flex items-center gap-2 text-base">
							<Key className="size-4 text-primary" />
							AES Encryption Key
						</CardTitle>
						<CardDescription>
							Used to decrypt API responses. AES-128-ECB (16 ASCII
							characters).
						</CardDescription>
					</CardHeader>
					<CardContent>
						<div className="space-y-2">
							<Input
								type="password"
								placeholder="e.g. cnf1tl65djs2wp3g"
								value={aesKey}
								onChange={(e) => setAesKey(e.target.value)}
								className="font-mono"
							/>
							<p className="text-xs text-muted-foreground">
								Leave empty if the game doesn&apos;t use
								encrypted API responses.
							</p>
						</div>
					</CardContent>
				</Card>

				{/* CDN Regex */}
				<Card>
					<CardHeader>
						<CardTitle className="text-base">CDN Regex</CardTitle>
						<CardDescription>
							Regular expression pattern to match CDN URLs for
							asset downloads.
						</CardDescription>
					</CardHeader>
					<CardContent>
						<div className="space-y-2">
							<Input
								placeholder="e.g. https://cdn\.example\.com/patch/.*"
								value={cdnRegex}
								onChange={(e) => setCdnRegex(e.target.value)}
								className="font-mono text-sm"
							/>
							<p className="text-xs text-muted-foreground">
								Used by the proxy to identify and capture game
								asset downloads.
							</p>
						</div>
					</CardContent>
				</Card>

				{/* API Headers */}
				<Card>
					<CardHeader className="flex flex-row items-start justify-between">
						<div className="space-y-1.5">
							<CardTitle className="text-base">
								API Headers
							</CardTitle>
							<CardDescription>
								Custom HTTP headers sent with API requests to
								the game server.
							</CardDescription>
						</div>
						<Button
							variant="outline"
							size="sm"
							onClick={addHeader}
							className="shrink-0"
						>
							<Plus className="mr-1.5 size-3.5" />
							Add Header
						</Button>
					</CardHeader>
					<CardContent>
						<div className="space-y-3">
							{headers.map((header, idx) => (
								<div
									key={`header-${idx}`}
									className="group flex items-center gap-2"
								>
									<Input
										placeholder="Header name"
										value={header.key}
										onChange={(e) =>
											updateHeader(
												idx,
												"key",
												e.target.value,
											)
										}
										className="flex-1 font-mono text-sm"
									/>
									<span className="text-muted-foreground">
										:
									</span>
									<Input
										placeholder="Value"
										value={header.value}
										onChange={(e) =>
											updateHeader(
												idx,
												"value",
												e.target.value,
											)
										}
										className="flex-2 font-mono text-sm"
									/>
									<Button
										variant="ghost"
										size="icon"
										className="size-8 shrink-0 text-muted-foreground opacity-0 transition-opacity group-hover:opacity-100 hover:text-destructive"
										onClick={() => removeHeader(idx)}
									>
										<Trash2 className="size-3.5" />
									</Button>
								</div>
							))}
							{headers.length === 0 && (
								<p className="text-center text-sm text-muted-foreground py-4">
									No headers configured.
								</p>
							)}
						</div>
					</CardContent>
				</Card>
			</div>

			{/* Save button */}
			<div className="sticky bottom-0 flex justify-end border-t bg-background/80 py-4 backdrop-blur-sm">
				<Button onClick={handleSave} disabled={saving} size="lg">
					{saving ? (
						<Loader2 className="mr-2 size-4 animate-spin" />
					) : (
						<Save className="mr-2 size-4" />
					)}
					Save Settings
				</Button>
			</div>
		</div>
	);
}
