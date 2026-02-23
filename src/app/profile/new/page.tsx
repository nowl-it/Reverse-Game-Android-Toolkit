"use client";

import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { useGameStore, type GameProfileConfig } from "@/store/game";
import {
	ArrowLeft,
	ArrowRight,
	Check,
	Download,
	ImagePlus,
	Loader2,
	Package,
	Sparkles,
	Trash2,
	X,
} from "lucide-react";
import Image from "next/image";
import { useRouter, useSearchParams } from "next/navigation";
import * as React from "react";
import { toast } from "sonner";

// ─── Types ───────────────────────────────────────────────────
interface StepProps {
	onNext: () => void;
	onBack?: () => void;
}

interface ProfileData {
	id: string;
	name: string;
	package_id: string;
	icon_preview: string | null;
	icon_file: File | null;
}

// ─── Constants ───────────────────────────────────────────────
const STEPS = [
	{ title: "Basic Info", description: "Name and identity" },
	{ title: "Game Details", description: "Package & engine" },
	{ title: "Review", description: "Confirm & save" },
] as const;

// ─── Step Indicator ──────────────────────────────────────────
function StepIndicator({
	currentStep,
	steps,
}: {
	currentStep: number;
	steps: typeof STEPS;
}) {
	return (
		<div className="flex items-center gap-2">
			{steps.map((step, i) => (
				<React.Fragment key={step.title}>
					<div className="flex items-center gap-2">
						<div
							className={`flex size-8 items-center justify-center rounded-full text-xs font-bold transition-all ${
								i < currentStep
									? "bg-primary text-primary-foreground"
									: i === currentStep
										? "bg-primary text-primary-foreground ring-4 ring-primary/20"
										: "bg-muted text-muted-foreground"
							}`}
						>
							{i < currentStep ? (
								<Check className="size-4" />
							) : (
								i + 1
							)}
						</div>
						<div className="hidden sm:block">
							<p
								className={`text-xs font-semibold ${i <= currentStep ? "text-foreground" : "text-muted-foreground"}`}
							>
								{step.title}
							</p>
							<p className="text-[10px] text-muted-foreground">
								{step.description}
							</p>
						</div>
					</div>
					{i < steps.length - 1 && (
						<div
							className={`h-px flex-1 transition-colors ${i < currentStep ? "bg-primary" : "bg-border"}`}
						/>
					)}
				</React.Fragment>
			))}
		</div>
	);
}

// ─── Step 1: Basic Info ──────────────────────────────────────
function StepBasicInfo({
	data,
	setData,
	onNext,
	isEditing,
}: StepProps & {
	data: ProfileData;
	setData: React.Dispatch<React.SetStateAction<ProfileData>>;
	isEditing: boolean;
}) {
	const fileInputRef = React.useRef<HTMLInputElement>(null);

	const handleNameChange = (name: string) => {
		setData((prev) => ({
			...prev,
			name,
			// Auto-generate ID from name (only when creating new)
			...(isEditing
				? {}
				: {
						id: name
							.toLowerCase()
							.replace(/[^a-z0-9]+/g, "-")
							.replace(/^-|-$/g, ""),
					}),
		}));
	};

	const handleIconSelect = (e: React.ChangeEvent<HTMLInputElement>) => {
		const file = e.target.files?.[0];
		if (!file) return;

		const validTypes = [
			"image/png",
			"image/jpeg",
			"image/gif",
			"image/webp",
			"image/svg+xml",
		];
		if (!validTypes.includes(file.type)) {
			toast.error(
				"Please select a valid image file (PNG, JPG, GIF, WebP, SVG)",
			);
			return;
		}
		if (file.size > 5 * 1024 * 1024) {
			toast.error("Image must be smaller than 5MB");
			return;
		}

		const reader = new FileReader();
		reader.onload = (ev) => {
			setData((prev) => ({
				...prev,
				icon_preview: ev.target?.result as string,
				icon_file: file,
			}));
		};
		reader.readAsDataURL(file);
	};

	const clearIcon = () => {
		setData((prev) => ({ ...prev, icon_preview: null, icon_file: null }));
		if (fileInputRef.current) fileInputRef.current.value = "";
	};

	const isValid = data.name.trim().length > 0 && data.id.trim().length > 0;

	return (
		<div className="space-y-6">
			<div>
				<h2 className="text-xl font-bold">What game is this for?</h2>
				<p className="mt-1 text-sm text-muted-foreground">
					Give your profile a name and optionally pick an icon.
				</p>
			</div>

			{/* Icon + Name row */}
			<div className="flex items-start gap-5">
				{/* Icon picker */}
				<div className="flex flex-col items-center gap-1.5">
					<button
						type="button"
						onClick={() => fileInputRef.current?.click()}
						className="group relative flex size-20 shrink-0 items-center justify-center overflow-hidden rounded-xl border-2 border-dashed border-muted-foreground/25 bg-muted/50 transition-all hover:border-primary/50 hover:bg-muted"
					>
						{data.icon_preview ? (
							<>
								<Image
									src={data.icon_preview}
									alt="Icon"
									width={80}
									height={80}
									className="size-full object-cover"
									unoptimized
								/>
								<div className="absolute inset-0 flex items-center justify-center bg-black/50 opacity-0 transition-opacity group-hover:opacity-100">
									<ImagePlus className="size-5 text-white" />
								</div>
							</>
						) : (
							<div className="flex flex-col items-center gap-1 text-muted-foreground">
								<ImagePlus className="size-6" />
								<span className="text-[10px]">Icon</span>
							</div>
						)}
					</button>
					{data.icon_preview && (
						<button
							type="button"
							onClick={clearIcon}
							className="flex items-center gap-0.5 text-[10px] text-muted-foreground transition-colors hover:text-destructive"
						>
							<X className="size-3" />
							Remove
						</button>
					)}
					<input
						ref={fileInputRef}
						type="file"
						accept="image/png,image/jpeg,image/gif,image/webp,image/svg+xml"
						onChange={handleIconSelect}
						className="hidden"
					/>
				</div>

				{/* Name + ID */}
				<div className="flex-1 space-y-4">
					<div className="space-y-2">
						<Label htmlFor="profile-name">Display Name</Label>
						<Input
							id="profile-name"
							placeholder="e.g. King God Castle"
							value={data.name}
							onChange={(e) => handleNameChange(e.target.value)}
							autoFocus
						/>
					</div>
					<div className="space-y-2">
						<Label htmlFor="profile-id">
							Profile ID
							{!isEditing && (
								<span className="ml-1.5 text-[10px] text-muted-foreground">
									(auto-generated)
								</span>
							)}
						</Label>
						<Input
							id="profile-id"
							placeholder="my-game"
							value={data.id}
							onChange={(e) =>
								setData((prev) => ({
									...prev,
									id: e.target.value,
								}))
							}
							disabled={isEditing}
							className={isEditing ? "opacity-60" : ""}
						/>
					</div>
				</div>
			</div>

			{/* Navigation */}
			<div className="flex justify-end pt-2">
				<Button onClick={onNext} disabled={!isValid}>
					Continue
					<ArrowRight className="ml-2 size-4" />
				</Button>
			</div>
		</div>
	);
}

// ─── Step 2: Game Details ────────────────────────────────────
function StepGameDetails({
	data,
	setData,
	onNext,
	onBack,
}: StepProps & {
	data: ProfileData;
	setData: React.Dispatch<React.SetStateAction<ProfileData>>;
}) {
	return (
		<div className="space-y-6">
			<div>
				<h2 className="text-xl font-bold">Technical Details</h2>
				<p className="mt-1 text-sm text-muted-foreground">
					Configure the Android package and game engine.
				</p>
			</div>

			{/* Package ID */}
			<div className="space-y-2">
				<Label htmlFor="package-id">Android Package ID</Label>
				<div className="relative">
					<Package className="absolute left-3 top-1/2 size-4 -translate-y-1/2 text-muted-foreground" />
					<Input
						id="package-id"
						placeholder="com.example.mygame"
						value={data.package_id}
						onChange={(e) =>
							setData((prev) => ({
								...prev,
								package_id: e.target.value,
							}))
						}
						className="pl-9"
					/>
				</div>
				<p className="text-xs text-muted-foreground">
					The Android application package name. Used for downloading
					APKs via apkeep.
				</p>
			</div>

			{/* Game Engine - Unity only */}
			<div className="space-y-2">
				<Label>Game Engine</Label>
				<Card className="border-primary/50 bg-primary/5">
					<CardContent className="flex items-center gap-3 p-4">
						<div className="flex size-10 items-center justify-center rounded-lg bg-primary/10">
							<svg
								viewBox="0 0 24 24"
								className="size-5 text-primary"
								fill="currentColor"
								aria-hidden="true"
							>
								<title>Unity Engine</title>
								<path d="M10.4 18l-2-3.4L5 18H2.5L7 12 2.5 6H5l3.4 3.4L10.4 6h2.5l-2 3.4L13 12l-2.1 2.6 2 3.4h-2.5zm6.7 0l-2-3.4L17 18h2.5L15 12l4.5-6H17l-1.9 3.4L13.1 6h-2.5l2 3.4L10.5 12l2.1 2.6-2 3.4h2.5z" />
							</svg>
						</div>
						<div className="flex-1">
							<div className="flex items-center gap-2">
								<span className="font-semibold">Unity</span>
								<Badge
									variant="secondary"
									className="h-4 px-1.5 py-0 text-[10px]"
								>
									Supported
								</Badge>
							</div>
							<p className="text-xs text-muted-foreground">
								Currently the only supported engine. More coming
								soon.
							</p>
						</div>
					</CardContent>
				</Card>
			</div>

			{/* Navigation */}
			<div className="flex justify-between pt-2">
				<Button variant="ghost" onClick={onBack}>
					<ArrowLeft className="mr-2 size-4" />
					Back
				</Button>
				<Button onClick={onNext}>
					Continue
					<ArrowRight className="ml-2 size-4" />
				</Button>
			</div>
		</div>
	);
}

// ─── Step 3: Review ──────────────────────────────────────────
function StepReview({
	data,
	onBack,
	onSave,
	isSaving,
	isEditing,
	onDelete,
	onExport,
}: {
	data: ProfileData;
	onBack: () => void;
	onSave: () => void;
	isSaving: boolean;
	isEditing: boolean;
	onDelete?: () => void;
	onExport?: () => void;
}) {
	return (
		<div className="space-y-6">
			<div>
				<h2 className="text-xl font-bold">Review & Save</h2>
				<p className="mt-1 text-sm text-muted-foreground">
					Double-check your profile before saving.
				</p>
			</div>

			{/* Summary card */}
			<Card className="overflow-hidden">
				<CardContent className="p-0">
					{/* Header with icon + name */}
					<div className="flex items-center gap-4 border-b bg-muted/30 p-5">
						{data.icon_preview ? (
							<Image
								src={data.icon_preview}
								alt={data.name}
								width={56}
								height={56}
								className="size-14 rounded-xl object-cover shadow-sm"
								unoptimized
							/>
						) : (
							<div className="flex size-14 items-center justify-center rounded-xl bg-muted text-muted-foreground">
								<Sparkles className="size-6" />
							</div>
						)}
						<div>
							<h3 className="text-lg font-bold">{data.name}</h3>
							<p className="text-xs text-muted-foreground font-mono">
								{data.id}
							</p>
						</div>
					</div>

					{/* Details */}
					<div className="divide-y">
						<div className="flex items-center justify-between px-5 py-3">
							<span className="text-sm text-muted-foreground">
								Package ID
							</span>
							<span className="text-sm font-medium font-mono">
								{data.package_id || (
									<span className="text-muted-foreground italic">
										Not set
									</span>
								)}
							</span>
						</div>
						<div className="flex items-center justify-between px-5 py-3">
							<span className="text-sm text-muted-foreground">
								Game Engine
							</span>
							<Badge variant="secondary">Unity</Badge>
						</div>
					</div>
				</CardContent>
			</Card>

			{/* Navigation */}
			<div className="flex items-center justify-between pt-2">
				<div className="flex items-center gap-2">
					<Button
						variant="ghost"
						onClick={onBack}
						disabled={isSaving}
					>
						<ArrowLeft className="mr-2 size-4" />
						Back
					</Button>
					{isEditing && onDelete && (
						<Button
							variant="destructive"
							size="sm"
							onClick={onDelete}
							disabled={isSaving}
						>
							<Trash2 className="mr-2 size-3.5" />
							Delete Profile
						</Button>
					)}
					{isEditing && onExport && (
						<Button
							variant="outline"
							size="sm"
							onClick={onExport}
							disabled={isSaving}
						>
							<Download className="mr-2 size-3.5" />
							Export
						</Button>
					)}
				</div>
				<Button onClick={onSave} disabled={isSaving}>
					{isSaving ? (
						<Loader2 className="mr-2 size-4 animate-spin" />
					) : (
						<Check className="mr-2 size-4" />
					)}
					{isEditing ? "Save Changes" : "Create Profile"}
				</Button>
			</div>
		</div>
	);
}

// ─── Main Page ───────────────────────────────────────────────
export default function ProfileWizardPage() {
	const router = useRouter();
	const searchParams = useSearchParams();
	const editId = searchParams.get("edit");
	const isEditing = !!editId;

	const {
		saveProfile,
		deleteProfile,
		getProfileConfig,
		exportProfileToFile,
		fetchGames,
		setActiveGame,
	} = useGameStore();

	const [step, setStep] = React.useState(0);
	const [isSaving, setIsSaving] = React.useState(false);
	const [existingIconPath, setExistingIconPath] = React.useState<
		string | undefined
	>();

	const [data, setData] = React.useState<ProfileData>({
		id: "",
		name: "",
		package_id: "",
		icon_preview: null,
		icon_file: null,
	});

	// Load existing profile data for editing
	React.useEffect(() => {
		if (!editId) return;

		let cancelled = false;
		(async () => {
			try {
				const config = await getProfileConfig(editId);
				if (cancelled) return;
				setData({
					id: config.id,
					name: config.name,
					package_id: config.package_id || "",
					icon_preview: config.icon_path || null,
					icon_file: null,
				});
				setExistingIconPath(config.icon_path);
			} catch {
				toast.error("Failed to load profile");
				router.back();
			}
		})();

		return () => {
			cancelled = true;
		};
	}, [editId, getProfileConfig, router]);

	const handleSave = async () => {
		setIsSaving(true);
		try {
			let iconPath: string | undefined = existingIconPath;

			// If a new icon was selected, save it via Tauri
			if (data.icon_file) {
				const { invoke } = await import("@tauri-apps/api/core");
				const arrayBuffer = await data.icon_file.arrayBuffer();
				const uint8Array = Array.from(new Uint8Array(arrayBuffer));
				const ext = data.icon_file.name.split(".").pop() || "png";
				iconPath = await invoke<string>("save_profile_icon", {
					profileId: data.id,
					iconData: uint8Array,
					extension: ext,
				});
			}

			const config: GameProfileConfig = {
				id: data.id,
				name: data.name,
				package_id: data.package_id || undefined,
				game_engine: "unity",
				icon_path: iconPath,
				cdn_regex: "",
				api_headers: {},
			};

			await saveProfile(config);
			await fetchGames();

			// Auto-select and navigate if creating
			if (!isEditing) {
				await setActiveGame(data.id);
				toast.success(`Profile "${data.name}" created!`);
				router.replace("/install");
			} else {
				toast.success("Profile updated");
				router.back();
			}
		} catch (error) {
			toast.error("Failed to save profile: " + String(error));
		} finally {
			setIsSaving(false);
		}
	};

	const handleDelete = async () => {
		if (!editId) return;
		setIsSaving(true);
		try {
			await deleteProfile(editId);
			toast.success("Profile deleted");
			router.replace("/");
		} catch (error) {
			toast.error("Failed to delete profile: " + String(error));
		} finally {
			setIsSaving(false);
		}
	};

	const handleExport = async () => {
		if (!editId) return;
		try {
			const saved = await exportProfileToFile(editId);
			if (saved) {
				toast.success("Profile exported to file");
			}
		} catch (error) {
			toast.error("Failed to export: " + String(error));
		}
	};

	return (
		<div className="space-y-8">
			<StepIndicator currentStep={step} steps={STEPS} />

			<Card className="overflow-hidden border-0 shadow-lg">
				<CardContent className="p-6 sm:p-8">
					{step === 0 && (
						<StepBasicInfo
							data={data}
							setData={setData}
							onNext={() => setStep(1)}
							isEditing={isEditing}
						/>
					)}
					{step === 1 && (
						<StepGameDetails
							data={data}
							setData={setData}
							onNext={() => setStep(2)}
							onBack={() => setStep(0)}
						/>
					)}
					{step === 2 && (
						<StepReview
							data={data}
							onBack={() => setStep(1)}
							onSave={handleSave}
							isSaving={isSaving}
							isEditing={isEditing}
							onDelete={isEditing ? handleDelete : undefined}
							onExport={isEditing ? handleExport : undefined}
						/>
					)}
				</CardContent>
			</Card>
		</div>
	);
}
