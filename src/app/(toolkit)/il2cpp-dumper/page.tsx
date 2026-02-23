"use client";

import { useMutation } from "@tanstack/react-query";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { open } from "@tauri-apps/plugin-dialog";
import { ArrowRight, FileCode, FolderOpen, Info, Loader2, Settings } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { toast } from "sonner";
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { Label } from "@/components/ui/label";
import { Separator } from "@/components/ui/separator";
import { useAppSettingStore } from "@/store/app/setting";
import { log } from "@/utils/logger";

export default function IL2CppDumperPage() {
	const toolsDirectory = useAppSettingStore((state) => state.toolsDirectory);
	const [xapkPath, setXapkPath] = useState<string | null>(null);
	const [executablePath, setExecutablePath] = useState<string | null>(null);
	const [metadataPath, setMetadataPath] = useState<string | null>(null);
	const [outputPath, setOutputPath] = useState<string | null>(null);
	const [logs, setLogs] = useState<string[]>([]);
	const [extracting, setExtracting] = useState(false);
	const logsEndRef = useRef<HTMLDivElement>(null);

	useEffect(() => {
		const setupListener = async () => {
			const unlisten = await listen<{ log: string }>("il2cpp-log", (event) => {
				setLogs((prev) => [...prev, event.payload.log]);
			});
			return unlisten;
		};

		let unlistenFn: (() => void) | null = null;
		void setupListener().then((fn) => {
			unlistenFn = fn;
		});

		return () => {
			if (unlistenFn) {
				unlistenFn();
			}
		};
	}, []);

	useEffect(() => {
		logsEndRef.current?.scrollIntoView({ behavior: "smooth" });
	}, []);

	const dumpMutation = useMutation({
		mutationFn: ({
			executable,
			metadata,
			output,
		}: {
			executable: string;
			metadata: string;
			output: string;
		}) => invoke("run_il2cpp_dumper", { executable, metadata, output, toolsDirectory }),
		onMutate: () => {
			setLogs([]);
		},
		onSuccess: () => {
			toast.success("IL2CPP dump completed successfully", {
				description: `Output saved to: ${outputPath}`,
				duration: 5000,
			});
		},
		onError: (error: Error) => {
			toast.error("IL2CPP dump failed", {
				description: error?.message || "",
				duration: 5000,
			});
		},
	});

	async function selectXapk() {
		const file = await open({
			title: "Select XAPK file",
			directory: false,
			multiple: false,
			filters: [
				{
					name: "XAPK File",
					extensions: ["xapk"],
				},
			],
		});
		if (!file) {
			toast.warning("No file selected");
			return;
		}
		setXapkPath(file);

		// Auto-extract files
		setExtracting(true);
		try {
			const result = await invoke<{ executable: string; metadata: string }>(
				"extract_il2cpp_files_from_xapk",
				{
					xapkPath: file,
				},
			);
			setExecutablePath(result.executable);
			setMetadataPath(result.metadata);
			toast.success("Files extracted successfully");
		} catch (error) {
			toast.error("Failed to extract files", {
				description: error instanceof Error ? error.message : String(error),
			});
			log.error("Failed to extract IL2CPP files", "IL2CppDumperPage", { xapkPath: file, error });
		} finally {
			setExtracting(false);
		}
	}

	async function selectExecutable() {
		const file = await open({
			title: "Select GameAssembly.so / libil2cpp.so",
			directory: false,
			multiple: false,
			filters: [
				{
					name: "Shared Library",
					extensions: ["so"],
				},
			],
		});
		if (!file) {
			toast.warning("No file selected");
			return;
		}
		setExecutablePath(file);
	}

	async function selectMetadata() {
		const file = await open({
			title: "Select global-metadata.dat",
			directory: false,
			multiple: false,
			filters: [
				{
					name: "Metadata File",
					extensions: ["dat"],
				},
			],
		});
		if (!file) {
			toast.warning("No file selected");
			return;
		}
		setMetadataPath(file);
	}

	async function selectOutput() {
		const dir = await open({
			title: "Select output directory",
			directory: true,
			multiple: false,
		});
		if (!dir) {
			toast.warning("No directory selected");
			return;
		}
		setOutputPath(dir);
	}

	async function onDumpSubmit() {
		if (!executablePath) {
			toast.warning("Please select executable file");
			return;
		}
		if (!metadataPath) {
			toast.warning("Please select metadata file");
			return;
		}
		if (!outputPath) {
			toast.warning("Please select output directory");
			return;
		}

		try {
			await dumpMutation.mutateAsync({
				executable: executablePath,
				metadata: metadataPath,
				output: outputPath,
			});
		} catch (error) {
			log.error("IL2CPP dump failed", "IL2CppDumperPage", {
				executable: executablePath,
				metadata: metadataPath,
				output: outputPath,
				error,
			});
		}
	}

	return (
		<div className="animate-in fade-in slide-in-from-bottom-4 space-y-6 py-6 duration-500">
			<div className="flex items-end justify-between">
				<div>
					<h2 className="text-3xl font-bold tracking-tight">IL2CPP Dumper</h2>
					<p className="text-muted-foreground mt-2 text-lg">
						Extract C# code structure from Unity IL2CPP binaries
					</p>
				</div>
				<Badge variant="outline" className="h-fit gap-1 px-3 py-1">
					<Settings className="size-3" />
					Analysis Tool
				</Badge>
			</div>
			<Separator />

			<Alert className="border-blue-200 bg-blue-50 dark:border-blue-900/50 dark:bg-blue-950/50">
				<Info className="size-4 text-blue-600 dark:text-blue-500" />
				<AlertTitle className="text-blue-900 dark:text-blue-100">About IL2CPP Dumper</AlertTitle>
				<AlertDescription className="text-blue-800 dark:text-blue-200">
					This tool extracts class structures, methods, and fields from Unity IL2CPP games. You can:
					<ul className="mt-2 list-inside list-disc space-y-1">
						<li>
							<strong>Auto-extract from XAPK:</strong> Select an XAPK file and files will be
							automatically extracted
						</li>
						<li>
							<strong>Manual selection:</strong> Select{" "}
							<code className="rounded bg-blue-100 px-1.5 py-0.5 font-mono text-sm dark:bg-blue-900/30">
								libil2cpp.so
							</code>{" "}
							and{" "}
							<code className="rounded bg-blue-100 px-1.5 py-0.5 font-mono text-sm dark:bg-blue-900/30">
								global-metadata.dat
							</code>{" "}
							individually
						</li>
					</ul>
				</AlertDescription>
			</Alert>

			<div className="space-y-6">
				<Card>
					<CardHeader>
						<CardTitle>Quick Extract from XAPK</CardTitle>
						<CardDescription>Automatically extract IL2CPP files from XAPK</CardDescription>
					</CardHeader>
					<CardContent className="space-y-4">
						<div className="space-y-2">
							<Label className="text-base font-semibold">XAPK File</Label>
							<div className="bg-muted/30 flex items-center justify-between rounded-lg border p-4">
								<div className="flex items-center gap-3">
									<div className="bg-primary/10 text-primary flex size-10 items-center justify-center rounded-md">
										<FileCode className="size-5" />
									</div>
									<div className="space-y-1">
										<p className="text-sm font-medium">
											{xapkPath ? xapkPath.split("/").pop() : "No XAPK selected"}
										</p>
										<p className="text-muted-foreground text-xs">
											{xapkPath || "Select XAPK to auto-extract IL2CPP files"}
										</p>
									</div>
								</div>
								<Button
									variant={xapkPath ? "secondary" : "default"}
									size="sm"
									onClick={selectXapk}
									disabled={extracting}
									className="mt-2"
								>
									{extracting ? (
										<>
											<Loader2 className="mr-2 size-4 animate-spin" />
											Extracting...
										</>
									) : xapkPath ? (
										"Change File"
									) : (
										"Select XAPK"
									)}
								</Button>
							</div>
						</div>
					</CardContent>
				</Card>

				<Card>
					<CardHeader>
						<CardTitle>Manual File Selection (Optional)</CardTitle>
						<CardDescription>
							Manually select files if auto-extraction failed or using extracted files
						</CardDescription>
					</CardHeader>
					<CardContent className="space-y-6">
						<div className="space-y-4">
							{/* Executable Selection */}
							<div className="space-y-2">
								<Label className="text-base font-semibold">Executable File</Label>
								<div className="bg-muted/30 flex items-center justify-between rounded-lg border p-4">
									<div className="flex items-center gap-3">
										<div className="bg-primary/10 text-primary flex size-10 items-center justify-center rounded-md">
											<FileCode className="size-5" />
										</div>
										<div className="space-y-1">
											<p className="text-sm font-medium">
												{executablePath
													? executablePath.split("/").pop()
													: "No executable selected"}
											</p>
											<p className="text-muted-foreground text-xs">
												{executablePath || "GameAssembly.so or libil2cpp.so"}
											</p>
										</div>
									</div>
									<Button
										variant={executablePath ? "secondary" : "outline"}
										size="sm"
										onClick={selectExecutable}
										className="mt-2"
									>
										{executablePath ? "Change File" : "Select File"}
									</Button>
								</div>
							</div>

							{/* Metadata Selection */}
							<div className="space-y-2">
								<Label className="text-base font-semibold">Metadata File</Label>
								<div className="bg-muted/30 flex items-center justify-between rounded-lg border p-4">
									<div className="flex items-center gap-3">
										<div className="bg-primary/10 text-primary flex size-10 items-center justify-center rounded-md">
											<FileCode className="size-5" />
										</div>
										<div className="space-y-1">
											<p className="text-sm font-medium">
												{metadataPath ? metadataPath.split("/").pop() : "No metadata selected"}
											</p>
											<p className="text-muted-foreground text-xs">
												{metadataPath || "global-metadata.dat"}
											</p>
										</div>
									</div>
									<Button
										variant={metadataPath ? "secondary" : "outline"}
										size="sm"
										onClick={selectMetadata}
										className="mt-2"
									>
										{metadataPath ? "Change File" : "Select File"}
									</Button>
								</div>
							</div>

							{/* Output Directory */}
							<div className="space-y-2">
								<Label className="text-base font-semibold">Output Directory</Label>
								<div className="bg-muted/30 flex items-center justify-between rounded-lg border p-4">
									<div className="flex items-center gap-3">
										<div className="bg-primary/10 text-primary flex size-10 items-center justify-center rounded-md">
											<FolderOpen className="size-5" />
										</div>
										<div className="space-y-1">
											<p className="text-sm font-medium">
												{outputPath ? outputPath.split("/").pop() : "No directory selected"}
											</p>
											<p className="text-muted-foreground text-xs">
												{outputPath || "Select output directory for dump results"}
											</p>
										</div>
									</div>
									<Button
										variant={outputPath ? "secondary" : "outline"}
										size="sm"
										onClick={selectOutput}
										className="mt-2"
									>
										{outputPath ? "Change Directory" : "Select Directory"}
									</Button>
								</div>
							</div>
						</div>

						<div className="flex items-center justify-end pt-4">
							<Button
								size="lg"
								onClick={onDumpSubmit}
								disabled={dumpMutation.isPending || !executablePath || !metadataPath || !outputPath}
								className="min-w-[200px]"
							>
								{dumpMutation.isPending ? (
									<>
										<Loader2 className="mr-2 size-4 animate-spin" />
										Dumping...
									</>
								) : (
									<>
										Start Dump
										<ArrowRight className="ml-2 size-4" />
									</>
								)}
							</Button>
						</div>
					</CardContent>
				</Card>

				{dumpMutation.isPending && logs.length > 0 && (
					<Card>
						<CardHeader>
							<CardTitle className="text-lg">IL2CPP Dumper Logs</CardTitle>
							<CardDescription>Real-time processing logs</CardDescription>
						</CardHeader>
						<CardContent>
							<div className="bg-muted max-h-[400px] overflow-y-auto rounded-lg p-4 font-mono text-xs">
								{logs.map((logLine, index) => (
									// biome-ignore lint/suspicious/noArrayIndexKey: append-only log list
									<div key={index} className="text-muted-foreground py-0.5">
										{logLine}
									</div>
								))}
								<div ref={logsEndRef} />
							</div>
						</CardContent>
					</Card>
				)}
			</div>
		</div>
	);
}
