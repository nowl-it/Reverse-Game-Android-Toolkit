"use client";

import Editor, { type Monaco } from "@monaco-editor/react";
import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import {
	CheckCircle2,
	ChevronLeft,
	Download,
	FileText,
	FolderOpen,
	Package,
	RefreshCw,
	Search,
	XCircle,
} from "lucide-react";
import type { editor } from "monaco-editor";
import { useCallback, useEffect, useMemo, useRef, useState, useTransition } from "react";
import { toast } from "sonner";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Progress } from "@/components/ui/progress";
import { ScrollArea } from "@/components/ui/scroll-area";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";

interface XmlFile {
	name: string;
	content: string;
	size: number;
}

interface XmlBundleDownloadResult {
	bundle_path: string;
	base_url: string;
	download_url: string;
}

interface DownloadStep {
	step: "idle" | "scanning" | "downloading" | "extracting" | "complete" | "error";
	message?: string;
	progress?: number;
}

// Threshold for preview truncation (5MB - Monaco handles large files well)
const MAX_PREVIEW_SIZE = 5 * 1024 * 1024;

export default function ConfigFilesPage() {
	const [xmlFiles, setXmlFiles] = useState<XmlFile[]>([]);
	const [selectedFile, setSelectedFile] = useState<XmlFile | null>(null);
	const [loading, setLoading] = useState(false);
	const [xmlDir, setXmlDir] = useState<string>("");
	const [searchQuery, setSearchQuery] = useState("");
	const [contentSearch, _setContentSearch] = useState("");
	const [debouncedContentSearch, setDebouncedContentSearch] = useState("");
	const [currentMatchIndex, setCurrentMatchIndex] = useState(0);
	const [detectedBaseUrl, setDetectedBaseUrl] = useState<string>("");
	const [customSavePath, setCustomSavePath] = useState<string>("");
	const [customLoadPath, setCustomLoadPath] = useState<string>("");
	const [downloadStep, setDownloadStep] = useState<DownloadStep>({
		step: "idle",
	});
	const [isPending, startTransition] = useTransition();
	const editorRef = useRef<editor.IStandaloneCodeEditor | null>(null);
	const monacoRef = useRef<Monaco | null>(null);
	const decorationsRef = useRef<string[]>([]);

	// biome-ignore lint/correctness/useExhaustiveDependencies: loadXmlDirectory is a hoisted function, only needs to run on mount
	useEffect(() => {
		void loadXmlDirectory();
	}, []);

	// Debounce content search
	useEffect(() => {
		const timer = setTimeout(() => {
			setDebouncedContentSearch(contentSearch);
		}, 500);

		return () => clearTimeout(timer);
	}, [contentSearch]);

	async function loadXmlDirectory() {
		try {
			const dir = await invoke<string>("get_xml_directory", {
				appHandle: null,
			});
			setXmlDir(dir);
			await loadXmlFiles(dir);
		} catch (error) {
			console.error("Failed to get XML directory:", error);
		}
	}

	async function loadXmlFiles(directory?: string) {
		const dir = directory || customLoadPath || xmlDir;
		if (!dir) return;

		setLoading(true);
		try {
			const files = await invoke<XmlFile[]>("list_xml_files", {
				directory: dir,
			});
			setXmlFiles(files);
			if (files.length > 0) {
				toast.success(`Loaded ${files.length} XML files`);
			}
		} catch (error) {
			console.error("Failed to load XML files:", error);
		} finally {
			setLoading(false);
		}
	}

	async function chooseSavePath() {
		try {
			const selected = await open({
				directory: true,
				multiple: false,
				title: "Choose save location for XML bundle",
			});

			if (selected && typeof selected === "string") {
				setCustomSavePath(selected);
				toast.success("Save location selected", {
					description: selected,
				});
			}
		} catch (error) {
			console.error("Failed to open folder picker:", error);
		}
	}

	async function chooseLoadPath() {
		try {
			const selected = await open({
				directory: true,
				multiple: false,
				title: "Choose folder to load XML files from",
			});

			if (selected && typeof selected === "string") {
				setCustomLoadPath(selected);
				toast.success("Load folder selected", {
					description: selected,
				});
				// Auto-load files from new directory
				await loadXmlFiles(selected);
			}
		} catch (error) {
			console.error("Failed to open folder picker:", error);
		}
	}

	async function downloadXmlBundle() {
		setDownloadStep({
			step: "scanning",
			message: "Scanning proxy database for CDN URL...",
		});

		try {
			const saveDir = customSavePath || xmlDir;

			const result = await invoke<XmlBundleDownloadResult>("download_xml_bundle_from_db", {
				appHandle: null,
				outputDir: saveDir,
			});

			setDetectedBaseUrl(result.base_url);
			setDownloadStep({
				step: "downloading",
				message: `Downloading from ${result.download_url}...`,
				progress: 50,
			});

			// Extract immediately
			setDownloadStep({
				step: "extracting",
				message: "Extracting XML files from Unity bundle...",
			});
			const extractedFiles = await invoke<string[]>("extract_xml_files", {
				bundlePath: result.bundle_path,
				outputDir: saveDir,
			});

			setDownloadStep({
				step: "complete",
				message: `Successfully extracted ${extractedFiles.length} XML files`,
				progress: 100,
			});

			toast.success(`Extracted ${extractedFiles.length} XML files`);

			// Reload files if saved to default location
			if (!customSavePath) {
				await loadXmlFiles();
			}

			// Reset after 3 seconds
			setTimeout(() => setDownloadStep({ step: "idle" }), 3000);
		} catch (error) {
			const errorMsg = error instanceof Error ? error.message : String(error);
			setDownloadStep({ step: "error", message: errorMsg });
			toast.error("Failed to download XML bundle", {
				description: errorMsg,
			});
		}
	}

	const filteredFiles = xmlFiles.filter((file) =>
		file.name.toLowerCase().includes(searchQuery.toLowerCase()),
	);

	// Memoize beautified content to avoid re-processing on re-renders
	const processedContent = useMemo(() => {
		if (!selectedFile) return null;

		const isTooLarge = selectedFile.size > MAX_PREVIEW_SIZE;
		if (isTooLarge) {
			return selectedFile.content.slice(0, MAX_PREVIEW_SIZE);
		}

		try {
			return selectedFile.content;
		} catch (error) {
			console.error("Failed to beautify XML:", error);
			return selectedFile.content;
		}
	}, [selectedFile]);

	const isContentTruncated = selectedFile && selectedFile.size > MAX_PREVIEW_SIZE;

	// Count matches for search
	const _matchCount = useMemo(() => {
		if (!processedContent || !debouncedContentSearch.trim()) return 0;

		const searchRegex = new RegExp(
			debouncedContentSearch.replace(/[.*+?^${}()|[\]\\]/g, "\\$&"),
			"gi",
		);
		const matches = processedContent.match(searchRegex);
		return matches ? matches.length : 0;
	}, [processedContent, debouncedContentSearch]);

	// Reset match index when search changes
	useEffect(() => {
		setCurrentMatchIndex(0);
	}, []);

	// Monaco editor mount handler
	const handleEditorDidMount = useCallback(
		(editor: editor.IStandaloneCodeEditor, monaco: Monaco) => {
			editorRef.current = editor;
			monacoRef.current = monaco;
		},
		[],
	);

	// Highlight search matches in Monaco
	useEffect(() => {
		if (!editorRef.current || !monacoRef.current || !processedContent) return;

		const editor = editorRef.current;
		const monaco = monacoRef.current;

		// Clear previous decorations
		if (decorationsRef.current.length > 0) {
			editor.deltaDecorations(decorationsRef.current, []);
		}

		if (!debouncedContentSearch.trim()) {
			decorationsRef.current = [];
			return;
		}

		const model = editor.getModel();
		if (!model) return;

		const searchRegex = new RegExp(
			debouncedContentSearch.replace(/[.*+?^${}()|[\]\\]/g, "\\$&"),
			"gi",
		);
		const newDecorations: editor.IModelDeltaDecoration[] = [];
		const text = model.getValue();
		let match: RegExpExecArray | null = searchRegex.exec(text);
		let matchIndex = 0;

		while (match !== null) {
			const startPos = model.getPositionAt(match.index);
			const endPos = model.getPositionAt(match.index + match[0].length);

			newDecorations.push({
				range: new monaco.Range(
					startPos.lineNumber,
					startPos.column,
					endPos.lineNumber,
					endPos.column,
				),
				options: {
					className: matchIndex === currentMatchIndex ? "search-match-current" : "search-match",
					inlineClassName:
						matchIndex === currentMatchIndex
							? "search-match-current-inline"
							: "search-match-inline",
				},
			});
			matchIndex++;
			match = searchRegex.exec(text);
		}

		const ids = editor.deltaDecorations(decorationsRef.current, newDecorations);
		decorationsRef.current = ids;

		// Scroll to current match
		if (newDecorations.length > 0 && currentMatchIndex < newDecorations.length) {
			const range = newDecorations[currentMatchIndex].range;
			editor.revealRangeInCenter(range);
		}
	}, [debouncedContentSearch, processedContent, currentMatchIndex]);

	function handleFileSelect(file: XmlFile) {
		startTransition(() => {
			setSelectedFile(file);
		});
	}

	function formatBytes(bytes: number): string {
		if (bytes === 0) return "0 B";
		const k = 1024;
		const sizes = ["B", "KB", "MB"];
		const i = Math.floor(Math.log(bytes) / Math.log(k));
		return `${parseFloat((bytes / k ** i).toFixed(2))} ${sizes[i]}`;
	}

	return (
		<div className="flex h-[calc(100vh-3.5rem)] flex-col md:h-screen">
			{/* Header */}
			<div className="bg-background border-b p-3 sm:p-4">
				<div className="flex flex-col gap-3 sm:flex-row sm:items-center sm:justify-between">
					<div>
						<h1 className="text-xl font-bold sm:text-2xl">Config Files</h1>
						<p className="text-muted-foreground text-xs sm:text-sm">
							Download game XML config files from CDN base URL
						</p>
					</div>
					{xmlFiles.length > 0 && (
						<div className="flex items-center gap-2">
							<Badge variant="outline" className="font-mono text-xs">
								<FileText className="mr-1 size-3" />
								{xmlFiles.length} files
							</Badge>
							<Badge variant="secondary" className="hidden font-mono text-xs sm:flex">
								<Package className="mr-1 size-3" />
								{formatBytes(xmlFiles.reduce((sum, f) => sum + f.size, 0))}
							</Badge>
						</div>
					)}
				</div>
			</div>

			{/* Main content */}
			<div className="flex flex-1 flex-col overflow-hidden lg:flex-row">
				{/* Left panel - Manifest/Files */}
				<div
					className={`flex h-full flex-col border-b lg:h-full lg:w-[30%] lg:min-w-[300px] lg:border-r lg:border-b-0 ${
						selectedFile ? "hidden lg:flex" : "h-full w-full"
					}`}
				>
					<Tabs defaultValue="download" className="flex h-full flex-col">
						<TabsList className="m-2 grid w-[calc(100%-1rem)] grid-cols-2 sm:w-[calc(100%-16px)]">
							<TabsTrigger value="download" className="cursor-pointer text-xs sm:text-sm">
								Download
							</TabsTrigger>
							<TabsTrigger value="local" className="cursor-pointer text-xs sm:text-sm">
								<span className="hidden sm:inline">Local Files</span>
								<span className="sm:hidden">Local</span>
								{xmlFiles.length > 0 && (
									<Badge
										variant="secondary"
										className="ml-1.5 h-4 px-1 text-[10px] sm:ml-2 sm:h-5 sm:px-1.5 sm:text-xs"
									>
										{xmlFiles.length}
									</Badge>
								)}
							</TabsTrigger>
						</TabsList>

						<TabsContent value="download" className="mt-0 flex-1 overflow-hidden">
							<div className="flex h-full flex-col">
								{/* Download Controls */}
								<div className="space-y-2.5 border-b p-3 sm:space-y-3 sm:p-4">
									{/* Save Location */}
									<div>
										<span className="block text-xs font-medium sm:text-sm">Save Location</span>
										<div className="mt-1 flex gap-2">
											<Input
												value={customSavePath || xmlDir}
												readOnly
												className="flex-1 truncate font-mono text-[10px] sm:text-xs"
												placeholder="Default location"
											/>
											<Button
												onClick={() => void chooseSavePath()}
												variant="outline"
												size="sm"
												className="shrink-0 cursor-pointer"
											>
												<FolderOpen className="size-4" />
											</Button>
										</div>
										{customSavePath && (
											<Button
												onClick={() => setCustomSavePath("")}
												variant="ghost"
												size="sm"
												className="mt-1 h-auto cursor-pointer p-1 text-xs"
											>
												Reset to default
											</Button>
										)}
									</div>

									{/* Download Button */}
									<Button
										onClick={() => void downloadXmlBundle()}
										className="w-full cursor-pointer"
										size="sm"
										disabled={
											downloadStep.step !== "idle" &&
											downloadStep.step !== "complete" &&
											downloadStep.step !== "error"
										}
									>
										<Download className="mr-2 size-4" />
										{downloadStep.step === "idle" ||
										downloadStep.step === "complete" ||
										downloadStep.step === "error"
											? "Download XML Bundle"
											: downloadStep.message}
									</Button>
									<p className="text-muted-foreground text-xs">
										Automatically finds base URL from proxy database and downloads XML config files
									</p>

									{/* Progress indicator */}
									{(downloadStep.step === "scanning" ||
										downloadStep.step === "downloading" ||
										downloadStep.step === "extracting") && (
										<div className="space-y-2 rounded-md border border-blue-500/50 bg-blue-500/10 p-3">
											<div className="flex items-center gap-2">
												<div className="size-2 animate-pulse rounded-full bg-blue-500" />
												<p className="text-xs font-medium text-blue-600 dark:text-blue-400">
													{downloadStep.step === "scanning" &&
														"Step 1/3: Scanning proxy database..."}
													{downloadStep.step === "downloading" &&
														"Step 2/3: Downloading XML bundle..."}
													{downloadStep.step === "extracting" &&
														"Step 3/3: Extracting XML files..."}
												</p>
											</div>
											<Progress
												value={
													downloadStep.step === "scanning"
														? 15
														: downloadStep.step === "downloading"
															? 50
															: 85
												}
												className="h-1.5"
											/>
										</div>
									)}

									{/* Status indicators */}
									{downloadStep.step === "complete" && (
										<div className="flex items-center gap-2 rounded-md border border-green-500/50 bg-green-500/10 p-3">
											<CheckCircle2 className="size-4 text-green-500" />
											<p className="text-xs text-green-600 dark:text-green-400">
												{downloadStep.message}
											</p>
										</div>
									)}

									{downloadStep.step === "error" && (
										<div className="flex items-center gap-2 rounded-md border border-red-500/50 bg-red-500/10 p-3">
											<XCircle className="size-4 text-red-500" />
											<p className="text-xs text-red-600 dark:text-red-400">
												{downloadStep.message}
											</p>
										</div>
									)}

									{detectedBaseUrl && (
										<div className="bg-muted rounded-md border p-3">
											<p className="text-xs font-medium">Detected Base URL:</p>
											<p className="text-muted-foreground mt-1 font-mono text-xs">
												{detectedBaseUrl}
											</p>
										</div>
									)}
								</div>

								<div className="flex flex-1 flex-col items-center justify-center p-8 text-center">
									<Package className="text-muted-foreground mb-4 size-16" />
									<h3 className="text-muted-foreground mb-2 text-lg font-medium">
										Download from Proxy
									</h3>
									<p className="text-muted-foreground max-w-sm text-sm">
										Click the button to download XML bundle. Base URL will be extracted from
										captured game traffic in proxy database.
									</p>
								</div>
							</div>
						</TabsContent>
						<TabsContent value="local" className="mt-0 flex h-full flex-col overflow-hidden">
							{/* Load directory controls */}
							<div className="bg-muted/30 space-y-2.5 border-b p-3 sm:space-y-3 sm:p-4">
								{/* Current directory */}
								<div>
									<span className="mb-2 block text-xs font-semibold sm:text-sm">
										Load From Directory
									</span>
									<div className="flex gap-2">
										<Input
											value={customLoadPath || xmlDir}
											readOnly
											className="flex-1 truncate font-mono text-[10px] sm:text-xs"
											placeholder="Default XML directory"
										/>
										<Button
											onClick={() => void chooseLoadPath()}
											variant="default"
											size="sm"
											className="shrink-0 cursor-pointer"
											title="Choose folder"
										>
											<FolderOpen className="mr-1.5 size-3.5 sm:mr-2 sm:size-4" />
											<span className="text-xs sm:text-sm">Choose</span>
										</Button>
									</div>
									{customLoadPath && (
										<Button
											onClick={() => {
												setCustomLoadPath("");
												void loadXmlFiles();
											}}
											variant="ghost"
											size="sm"
											className="mt-1.5 h-auto cursor-pointer p-1 text-xs"
										>
											Reset to default directory
										</Button>
									)}
								</div>

								{/* Refresh button */}
								<Button
									onClick={() => void loadXmlFiles()}
									disabled={loading}
									variant="outline"
									size="sm"
									className="w-full cursor-pointer transition-colors duration-200"
								>
									<RefreshCw className={`mr-2 size-4 ${loading ? "animate-spin" : ""}`} />
									Refresh Local Files
								</Button>
							</div>

							{/* Search */}
							<div className="border-b p-3">
								<div className="relative">
									<Search className="text-muted-foreground absolute top-2.5 left-2 size-4" />
									<Input
										placeholder="Search XML files..."
										value={searchQuery}
										onChange={(e) => setSearchQuery(e.target.value)}
										className="pl-8"
									/>
								</div>
							</div>
							{/* File list */}
							<ScrollArea className="flex-1 overflow-hidden">
								<div className="p-2">
									{filteredFiles.length === 0 ? (
										<div className="flex flex-col items-center justify-center py-16 text-center">
											<div className="bg-muted/50 mb-4 rounded-full p-6">
												<Package className="text-muted-foreground size-12" />
											</div>
											<h3 className="mb-2 font-semibold">
												{xmlFiles.length === 0 ? "No XML files found" : "No matching files"}
											</h3>
											<p className="text-muted-foreground mb-4 max-w-sm text-sm">
												{xmlFiles.length === 0
													? "Download XML config files from the Download tab to get started"
													: "Try adjusting your search query"}
											</p>
											{xmlFiles.length === 0 && (
												<Badge variant="outline" className="text-xs">
													<Download className="mr-1 size-3" />
													Go to Download tab
												</Badge>
											)}
										</div>
									) : (
										<div className="space-y-1">
											{filteredFiles.map((file) => (
												<button
													key={file.name}
													onClick={() => handleFileSelect(file)}
													type="button"
													disabled={isPending}
													className={`hover:bg-accent w-full cursor-pointer rounded-md p-3 text-left transition-colors duration-200 disabled:opacity-50 ${
														selectedFile?.name === file.name ? "bg-accent" : ""
													}`}
												>
													<div className="flex items-start justify-between gap-2">
														<div className="min-w-0 flex-1">
															<div className="flex items-center gap-2">
																<FileText className="size-4 shrink-0" />
																<span className="truncate font-mono text-sm">{file.name}</span>
															</div>
															<p className="text-muted-foreground mt-1 text-xs">
																{formatBytes(file.size)}
															</p>
														</div>
													</div>
												</button>
											))}
										</div>
									)}
								</div>
							</ScrollArea>
						</TabsContent>
					</Tabs>
				</div>

				{/* Right panel - File content */}
				<div
					className={`flex flex-col lg:h-full lg:flex-1 ${selectedFile ? "h-full w-full" : "hidden lg:flex"}`}
				>
					{selectedFile ? (
						<div className="flex h-full flex-col overflow-hidden">
							{/* File header */}
							<div className="bg-muted/30 border-b p-3 sm:p-4">
								<div className="mb-2 flex items-center lg:hidden">
									<Button
										onClick={() => setSelectedFile(null)}
										variant="ghost"
										size="sm"
										className="-ml-2 h-8 gap-1 p-2"
									>
										<ChevronLeft className="size-4" />
										Back
									</Button>
								</div>
								<div className="space-y-3">
									<div className="flex flex-col gap-2.5 sm:flex-row sm:items-center sm:justify-between">
										<div className="min-w-0 flex-1">
											<h2 className="truncate font-mono text-sm font-semibold sm:text-base lg:text-lg">
												{selectedFile.name}
											</h2>
											<p className="text-muted-foreground text-xs sm:text-sm">
												{formatBytes(selectedFile.size)}
											</p>
										</div>
										<Button
											onClick={() => {
												void navigator.clipboard.writeText(selectedFile.content);
												toast.success("Copied to clipboard");
											}}
											variant="outline"
											size="sm"
											className="shrink-0 cursor-pointer transition-colors duration-200"
										>
											Copy
										</Button>
									</div>
								</div>
							</div>

							{/* File content - Monaco Editor */}
							<div className="flex-1 overflow-hidden">
								{isPending ? (
									<div className="flex h-64 items-center justify-center">
										<div className="text-muted-foreground flex flex-col items-center gap-3">
											<RefreshCw className="size-8 animate-spin" />
											<p className="text-sm">Loading file...</p>
										</div>
									</div>
								) : (
									<>
										{isContentTruncated && (
											<div className="mx-2 mb-2 rounded-lg border border-yellow-500/50 bg-yellow-500/10 p-3 sm:mx-3 lg:mx-4">
												<p className="text-xs text-yellow-600 dark:text-yellow-500">
													⚠️ File is too large ({formatBytes(selectedFile.size)}
													). Showing first {formatBytes(MAX_PREVIEW_SIZE)} only.
												</p>
											</div>
										)}
										<Editor
											height="100%"
											defaultLanguage="xml"
											value={processedContent || ""}
											theme="vs-dark"
											onMount={handleEditorDidMount}
											options={{
												readOnly: true,
												minimap: { enabled: true },
												fontSize: 13,
												lineNumbers: "on",
												wordWrap: "on",
												scrollBeyondLastLine: false,
												automaticLayout: true,
												folding: true,
												foldingStrategy: "indentation",
												renderLineHighlight: "line",
												selectionHighlight: true,
												occurrencesHighlight: "singleFile",
												find: {
													addExtraSpaceOnTop: false,
													autoFindInSelection: "never",
													seedSearchStringFromSelection: "never",
												},
											}}
										/>
									</>
								)}
							</div>
						</div>
					) : (
						<div className="flex h-full flex-col items-center justify-center text-center">
							<FileText className="text-muted-foreground mb-4 size-16" />
							<h3 className="text-muted-foreground mb-2 text-lg font-medium">No file selected</h3>
							<p className="text-muted-foreground max-w-sm text-sm">
								Select an XML file from the list to view its contents
							</p>
						</div>
					)}
				</div>
			</div>

			{/* Monaco search highlight styles */}
			<style jsx global>{`
				.search-match {
					background-color: rgba(255, 213, 0, 0.4) !important;
				}
				.search-match-current {
					background-color: rgba(239, 68, 68, 0.6) !important;
				}
				.search-match-inline {
					border-bottom: 2px solid #ffd500;
				}
				.search-match-current-inline {
					border-bottom: 2px solid #ef4444;
				}
			`}</style>
		</div>
	);
}
