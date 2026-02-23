"use client";

import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import { Edit, FileText, FolderOpen, GitCompare, Minus, Plus } from "lucide-react";
import { useState } from "react";
import { toast } from "sonner";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { ScrollArea } from "@/components/ui/scroll-area";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";

interface FileInfo {
	path: string;
	size: number;
	modified: number;
}

interface ComparisonSummary {
	total_added: number;
	total_removed: number;
	total_modified: number;
	total_unchanged: number;
	new_heroes: string[];
	removed_heroes: string[];
	new_assets: Record<string, number>;
}

interface ComparisonResult {
	added_files: FileInfo[];
	removed_files: FileInfo[];
	modified_files: FileInfo[];
	unchanged_files: FileInfo[];
	summary: ComparisonSummary;
}

export default function ComparePage() {
	const [oldPath, setOldPath] = useState("");
	const [newPath, setNewPath] = useState("");
	const [filterPattern, setFilterPattern] = useState("");
	const [comparing, setComparing] = useState(false);
	const [result, setResult] = useState<ComparisonResult | null>(null);

	const selectOldDirectory = async () => {
		try {
			const selected = await open({
				directory: true,
				multiple: false,
				title: "Select Old Version Unity Project",
			});

			if (selected && typeof selected === "string") {
				setOldPath(selected);
			}
		} catch (error) {
			toast.error("Failed to select directory");
			console.error(error);
		}
	};

	const selectNewDirectory = async () => {
		try {
			const selected = await open({
				directory: true,
				multiple: false,
				title: "Select New Version Unity Project",
			});

			if (selected && typeof selected === "string") {
				setNewPath(selected);
			}
		} catch (error) {
			toast.error("Failed to select directory");
			console.error(error);
		}
	};

	const compareProjects = async () => {
		if (!oldPath || !newPath) {
			toast.error("Please select both old and new project directories");
			return;
		}

		setComparing(true);
		try {
			const comparisonResult = await invoke<ComparisonResult>("compare_unity_projects", {
				oldPath,
				newPath,
				filterPattern: filterPattern || null,
			});

			setResult(comparisonResult);
			toast.success("Comparison completed successfully");
		} catch (error) {
			toast.error(`Comparison failed: ${error}`);
			console.error(error);
		} finally {
			setComparing(false);
		}
	};

	const formatFileSize = (bytes: number): string => {
		if (bytes < 1024) return `${bytes} B`;
		if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(2)} KB`;
		return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
	};

	const formatDate = (timestamp: number): string => {
		return new Date(timestamp * 1000).toLocaleString();
	};

	return (
		<div className="flex h-full flex-col gap-4 p-4">
			<Card>
				<CardHeader>
					<CardTitle className="flex items-center gap-2">
						<GitCompare className="h-5 w-5" />
						Compare Unity Project Versions
					</CardTitle>
					<CardDescription>
						Compare two Unity project versions to find new, removed, or modified assets
					</CardDescription>
				</CardHeader>
				<CardContent className="space-y-4">
					{/* Directory Selection */}
					<div className="grid grid-cols-2 gap-4">
						<div className="space-y-2">
							<Label>Old Version (Base)</Label>
							<div className="flex gap-2">
								<Input
									value={oldPath}
									onChange={(e) => setOldPath(e.target.value)}
									placeholder="Select old version directory..."
									readOnly
								/>
								<Button onClick={selectOldDirectory} variant="outline" size="icon">
									<FolderOpen className="h-4 w-4" />
								</Button>
							</div>
						</div>

						<div className="space-y-2">
							<Label>New Version (Compare)</Label>
							<div className="flex gap-2">
								<Input
									value={newPath}
									onChange={(e) => setNewPath(e.target.value)}
									placeholder="Select new version directory..."
									readOnly
								/>
								<Button onClick={selectNewDirectory} variant="outline" size="icon">
									<FolderOpen className="h-4 w-4" />
								</Button>
							</div>
						</div>
					</div>

					{/* Filter */}
					<div className="space-y-2">
						<Label>Filter Pattern (Optional)</Label>
						<Input
							value={filterPattern}
							onChange={(e) => setFilterPattern(e.target.value)}
							placeholder="e.g., Assets/01_Fx, .png, Hero"
						/>
					</div>

					{/* Compare Button */}
					<Button
						onClick={compareProjects}
						disabled={comparing || !oldPath || !newPath}
						className="w-full"
					>
						<GitCompare className="mr-2 h-4 w-4" />
						{comparing ? "Comparing..." : "Compare Projects"}
					</Button>
				</CardContent>
			</Card>

			{/* Results */}
			{result && (
				<Card className="flex-1">
					<CardHeader>
						<CardTitle>Comparison Results</CardTitle>
						<div className="flex flex-wrap gap-2">
							<Badge variant="default" className="bg-green-600">
								<Plus className="mr-1 h-3 w-3" />
								{result.summary.total_added} Added
							</Badge>
							<Badge variant="default" className="bg-red-600">
								<Minus className="mr-1 h-3 w-3" />
								{result.summary.total_removed} Removed
							</Badge>
							<Badge variant="default" className="bg-yellow-600">
								<Edit className="mr-1 h-3 w-3" />
								{result.summary.total_modified} Modified
							</Badge>
							<Badge variant="outline">
								<FileText className="mr-1 h-3 w-3" />
								{result.summary.total_unchanged} Unchanged
							</Badge>
						</div>
					</CardHeader>
					<CardContent>
						<Tabs defaultValue="summary" className="h-full">
							<TabsList className="grid w-full grid-cols-5">
								<TabsTrigger value="summary">Summary</TabsTrigger>
								<TabsTrigger value="added">Added ({result.added_files.length})</TabsTrigger>
								<TabsTrigger value="removed">Removed ({result.removed_files.length})</TabsTrigger>
								<TabsTrigger value="modified">
									Modified ({result.modified_files.length})
								</TabsTrigger>
								<TabsTrigger value="unchanged">
									Unchanged ({result.unchanged_files.length})
								</TabsTrigger>
							</TabsList>

							<TabsContent value="summary" className="space-y-4">
								{/* New Heroes */}
								{result.summary.new_heroes.length > 0 && (
									<div>
										<h3 className="mb-2 font-semibold text-green-600">New Heroes</h3>
										<div className="flex flex-wrap gap-2">
											{result.summary.new_heroes.map((hero) => (
												<Badge key={hero} variant="outline" className="text-green-600">
													{hero}
												</Badge>
											))}
										</div>
									</div>
								)}

								{/* Removed Heroes */}
								{result.summary.removed_heroes.length > 0 && (
									<div>
										<h3 className="mb-2 font-semibold text-red-600">Removed Heroes</h3>
										<div className="flex flex-wrap gap-2">
											{result.summary.removed_heroes.map((hero) => (
												<Badge key={hero} variant="outline" className="text-red-600">
													{hero}
												</Badge>
											))}
										</div>
									</div>
								)}

								{/* New Assets by Category */}
								{Object.keys(result.summary.new_assets).length > 0 && (
									<div>
										<h3 className="mb-2 font-semibold">New Assets by Category</h3>
										<div className="grid grid-cols-2 gap-2 md:grid-cols-3 lg:grid-cols-4">
											{Object.entries(result.summary.new_assets).map(([category, count]) => (
												<Card key={category}>
													<CardContent className="p-3">
														<div className="text-sm font-medium">{category}</div>
														<div className="text-2xl font-bold text-green-600">{count}</div>
													</CardContent>
												</Card>
											))}
										</div>
									</div>
								)}
							</TabsContent>

							<TabsContent value="added">
								<ScrollArea className="h-[500px]">
									<div className="space-y-2">
										{result.added_files.map((file) => (
											<Card key={file.path} className="border-l-4 border-l-green-600">
												<CardContent className="p-3">
													<div className="flex items-start justify-between">
														<div className="flex-1">
															<div className="font-mono text-sm">{file.path}</div>
															<div className="text-muted-foreground text-xs">
																Size: {formatFileSize(file.size)} • Modified:{" "}
																{formatDate(file.modified)}
															</div>
														</div>
														<Badge variant="outline" className="text-green-600">
															<Plus className="mr-1 h-3 w-3" />
															New
														</Badge>
													</div>
												</CardContent>
											</Card>
										))}
									</div>
								</ScrollArea>
							</TabsContent>

							<TabsContent value="removed">
								<ScrollArea className="h-[500px]">
									<div className="space-y-2">
										{result.removed_files.map((file) => (
											<Card key={file.path} className="border-l-4 border-l-red-600">
												<CardContent className="p-3">
													<div className="flex items-start justify-between">
														<div className="flex-1">
															<div className="font-mono text-sm">{file.path}</div>
															<div className="text-muted-foreground text-xs">
																Size: {formatFileSize(file.size)} • Modified:{" "}
																{formatDate(file.modified)}
															</div>
														</div>
														<Badge variant="outline" className="text-red-600">
															<Minus className="mr-1 h-3 w-3" />
															Removed
														</Badge>
													</div>
												</CardContent>
											</Card>
										))}
									</div>
								</ScrollArea>
							</TabsContent>

							<TabsContent value="modified">
								<ScrollArea className="h-[500px]">
									<div className="space-y-2">
										{result.modified_files.map((file) => (
											<Card key={file.path} className="border-l-4 border-l-yellow-600">
												<CardContent className="p-3">
													<div className="flex items-start justify-between">
														<div className="flex-1">
															<div className="font-mono text-sm">{file.path}</div>
															<div className="text-muted-foreground text-xs">
																Size: {formatFileSize(file.size)} • Modified:{" "}
																{formatDate(file.modified)}
															</div>
														</div>
														<Badge variant="outline" className="text-yellow-600">
															<Edit className="mr-1 h-3 w-3" />
															Modified
														</Badge>
													</div>
												</CardContent>
											</Card>
										))}
									</div>
								</ScrollArea>
							</TabsContent>

							<TabsContent value="unchanged">
								<ScrollArea className="h-[500px]">
									<div className="space-y-2">
										{result.unchanged_files.slice(0, 100).map((file) => (
											<Card key={file.path}>
												<CardContent className="p-3">
													<div className="flex items-start justify-between">
														<div className="flex-1">
															<div className="text-muted-foreground font-mono text-sm">
																{file.path}
															</div>
															<div className="text-muted-foreground text-xs">
																Size: {formatFileSize(file.size)}
															</div>
														</div>
													</div>
												</CardContent>
											</Card>
										))}
										{result.unchanged_files.length > 100 && (
											<div className="text-muted-foreground text-center text-sm">
												... and {result.unchanged_files.length - 100} more unchanged files
											</div>
										)}
									</div>
								</ScrollArea>
							</TabsContent>
						</Tabs>
					</CardContent>
				</Card>
			)}
		</div>
	);
}
