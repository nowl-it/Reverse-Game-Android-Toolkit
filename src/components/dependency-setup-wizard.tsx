"use client";

import { AlertCircle, CheckCircle2, Download, Wrench } from "lucide-react";
import { useEffect, useState } from "react";
import { ToolsDirectorySelector } from "@/components/tools-directory-selector";
import { Button } from "@/components/ui/button";
import {
	Card,
	CardContent,
	CardDescription,
	CardFooter,
	CardHeader,
	CardTitle,
} from "@/components/ui/card";
import { Progress } from "@/components/ui/progress";
import { Spinner } from "@/components/ui/spinner";
import { useDependencies } from "@/hooks/useDependencies";
import { useAppSettingStore } from "@/store/app/setting";

interface DependencySetupWizardProps {
	onComplete?: () => void;
	autoSetup?: boolean;
}

/**
 * Wizard component to check and setup required dependencies
 * Shows on first run or when tools are missing
 */
export function DependencySetupWizard({
	onComplete,
	autoSetup = false,
}: DependencySetupWizardProps) {
	const toolsDirectory = useAppSettingStore((state) => state.toolsDirectory);
	const {
		checking,
		dependencies,
		allAvailable,
		setupProgress,
		error,
		setupAllDependencies,
		setupDependency,
		isSettingUp,
	} = useDependencies();

	const [setupError, setSetupError] = useState<string>();
	const [hasStartedSetup, setHasStartedSetup] = useState(false);
	const [showDirectorySelector, setShowDirectorySelector] = useState(!toolsDirectory);

	const handleSetupAll = async () => {
		setSetupError(undefined);
		try {
			await setupAllDependencies();
		} catch (err) {
			setSetupError(err instanceof Error ? err.message : String(err));
		}
	};

	// Auto-setup if enabled and dependencies missing
	// biome-ignore lint/correctness/useExhaustiveDependencies: handleSetupAll is stable, only trigger on dependency status changes
	useEffect(() => {
		if (autoSetup && !checking && !allAvailable && !hasStartedSetup && !isSettingUp) {
			setHasStartedSetup(true);
			void handleSetupAll();
		}
	}, [autoSetup, checking, allAvailable, hasStartedSetup, isSettingUp]);

	// Call onComplete when all dependencies are available
	useEffect(() => {
		if (allAvailable && onComplete) {
			onComplete();
		}
	}, [allAvailable, onComplete]);

	const handleSetupSingle = async (toolName: string) => {
		setSetupError(undefined);
		try {
			await setupDependency(toolName);
		} catch (err) {
			setSetupError(err instanceof Error ? err.message : String(err));
		}
	};

	if (checking) {
		return (
			<Card className="mx-auto w-full max-w-2xl">
				<CardHeader>
					<CardTitle>Checking Dependencies</CardTitle>
					<CardDescription>Verifying required tools are installed...</CardDescription>
				</CardHeader>
				<CardContent className="flex items-center justify-center py-8">
					<Spinner className="h-8 w-8" />
				</CardContent>
			</Card>
		);
	}

	if (allAvailable) {
		return (
			<Card className="mx-auto w-full max-w-2xl">
				<CardHeader>
					<CardTitle className="flex items-center gap-2">
						<CheckCircle2 className="h-6 w-6 text-green-500" />
						All Dependencies Available
					</CardTitle>
					<CardDescription>All required tools are installed and ready to use.</CardDescription>
				</CardHeader>
				<CardContent>
					<div className="space-y-2">
						{dependencies.map((dep) => (
							<div
								key={dep.name}
								className="bg-sidebar/50 flex items-center justify-between rounded p-2"
							>
								<span className="font-medium">{dep.name}</span>
								<CheckCircle2 className="h-5 w-5 text-green-500" />
							</div>
						))}
					</div>
					{toolsDirectory && (
						<p className="text-muted-foreground mt-4 text-sm">Tools directory: {toolsDirectory}</p>
					)}
				</CardContent>
				{onComplete && (
					<CardFooter>
						<Button onClick={onComplete} className="w-full">
							Continue
						</Button>
					</CardFooter>
				)}
			</Card>
		);
	}

	const missingDeps = dependencies.filter((d) => !d.available);

	// Show directory selector if not set
	if (showDirectorySelector && missingDeps.length > 0) {
		return (
			<div className="mx-auto w-full max-w-2xl space-y-4">
				<ToolsDirectorySelector
					onSelected={() => setShowDirectorySelector(false)}
					required={true}
				/>
				<Card>
					<CardFooter className="pt-6">
						<Button
							onClick={() => setShowDirectorySelector(false)}
							className="w-full"
							variant="outline"
						>
							{toolsDirectory
								? "Tiếp tục với thư mục đã chọn"
								: "Bỏ qua - Sử dụng thư mục mặc định"}
						</Button>
					</CardFooter>
				</Card>
			</div>
		);
	}

	return (
		<Card className="mx-auto w-full max-w-2xl">
			<CardHeader>
				<CardTitle className="flex items-center gap-2">
					<Wrench className="h-6 w-6" />
					Setup Required Tools
				</CardTitle>
				<CardDescription>
					Some required tools are missing. They will be automatically downloaded and installed.
				</CardDescription>
			</CardHeader>
			<CardContent className="space-y-4">
				{/* Error display */}
				{(error || setupError) && (
					<div className="bg-destructive/10 text-destructive flex items-start gap-2 rounded p-3">
						<AlertCircle className="mt-0.5 h-5 w-5 shrink-0" />
						<div className="text-sm">{error || setupError}</div>
					</div>
				)}

				{/* Dependency list with status */}
				<div className="space-y-3">
					{dependencies.map((dep) => {
						const progress = setupProgress.get(dep.name);
						const _isActive = progress && progress.stage !== "complete";

						return (
							<div key={dep.name} className="bg-card space-y-2 rounded border p-3">
								<div className="flex items-center justify-between">
									<div className="flex items-center gap-2">
										<span className="font-medium">{dep.name}</span>
										{dep.available && <CheckCircle2 className="h-4 w-4 text-green-500" />}
									</div>
									{!dep.available && !isSettingUp && (
										<Button
											size="sm"
											variant="outline"
											onClick={() => void handleSetupSingle(dep.name)}
										>
											<Download className="mr-2 h-4 w-4" />
											Install
										</Button>
									)}
								</div>

								{/* Progress bar */}
								{progress && (
									<div className="space-y-1">
										<Progress value={progress.progress} className="h-2" />
										<div className="text-muted-foreground flex items-center justify-between text-xs">
											<span>
												{progress.stage === "checking" && "Checking..."}
												{progress.stage === "downloading" && "Downloading..."}
												{progress.stage === "building" && "Building..."}
												{progress.stage === "complete" && "Complete"}
												{progress.stage === "error" && "Error"}
											</span>
											<span>{progress.progress}%</span>
										</div>
										{progress.message && (
											<div className="text-muted-foreground space-y-0.5 text-xs">
												<p className="break-all">{progress.message}</p>
												{/* Show path info if in message */}
												{(progress.message.includes("Downloading from:") ||
													progress.message.includes("Saving to:") ||
													progress.message.includes("Installing to:")) && (
													<p className="text-[10px] italic opacity-70">
														Path information displayed above
													</p>
												)}
											</div>
										)}
									</div>
								)}
							</div>
						);
					})}
				</div>

				{/* Info box */}
				<div className="space-y-2 rounded bg-blue-500/10 p-3 text-sm">
					<p className="mb-1 font-medium text-blue-400">First-time Setup</p>
					<p className="text-muted-foreground">
						Tools will be downloaded from GitHub and built if necessary. This may take a few minutes
						depending on your internet connection and system performance.
					</p>
					<div className="mt-2 space-y-1 text-xs">
						<p className="text-muted-foreground">
							<span className="font-medium">Download from:</span> GitHub Releases (official
							repositories)
						</p>
						<p className="text-muted-foreground">
							<span className="font-medium">Install to:</span> {toolsDirectory} directory in app
							folder
						</p>
					</div>
				</div>
			</CardContent>
			<CardFooter className="flex gap-2">
				<Button
					onClick={() => void handleSetupAll()}
					disabled={isSettingUp || missingDeps.length === 0}
					className="flex-1"
				>
					{isSettingUp ? (
						<>
							<Spinner className="mr-2 h-4 w-4" />
							Setting up...
						</>
					) : (
						<>
							<Download className="mr-2 h-4 w-4" />
							Install All Missing Tools
						</>
					)}
				</Button>
			</CardFooter>
		</Card>
	);
}
