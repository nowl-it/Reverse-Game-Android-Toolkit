"use client";

import { Button } from "@/components/ui/button";
import {
	Card,
	CardContent,
	CardDescription,
	CardHeader,
	CardTitle,
} from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { useAppSettingStore } from "@/store/app/setting";
import { open } from "@tauri-apps/plugin-dialog";
import { FolderOpen } from "lucide-react";
import { useEffect, useState } from "react";

interface ToolsDirectorySelectorProps {
	onSelected?: (path: string) => void;
	required?: boolean;
}

/**
 * Component to select where to install tools
 * Shows current selection and allows browsing for new directory
 */
export function ToolsDirectorySelector({
	onSelected,
	required = false,
}: ToolsDirectorySelectorProps) {
	const { toolsDirectory, setToolsDirectory } = useAppSettingStore();
	const [localPath, setLocalPath] = useState<string>(toolsDirectory || "");

	useEffect(() => {
		if (toolsDirectory) {
			setLocalPath(toolsDirectory);
		}
	}, [toolsDirectory]);

	const handleSelectDirectory = async () => {
		try {
			const selected = await open({
				directory: true,
				multiple: false,
				title: "Chọn thư mục lưu tools",
			});

			if (selected && typeof selected === "string") {
				setLocalPath(selected);
				setToolsDirectory(selected);
				onSelected?.(selected);
			}
		} catch (error) {
			console.error("Failed to select directory:", error);
		}
	};

	return (
		<Card>
			<CardHeader>
				<CardTitle>Nơi lưu trữ Tools</CardTitle>
				<CardDescription>
					Chọn thư mục để lưu trữ các công cụ cần thiết (AssetRipper,
					apkeep, Il2CppDumper)
					{required && " - Bắt buộc trước khi tải"}
				</CardDescription>
			</CardHeader>
			<CardContent className="space-y-4">
				<div className="space-y-2">
					<Label htmlFor="tools-path">Đường dẫn thư mục</Label>
					<div className="flex gap-2">
						<Input
							id="tools-path"
							value={localPath}
							onChange={(e) => {
								const newPath = e.target.value;
								setLocalPath(newPath);
								setToolsDirectory(newPath || null);
							}}
							placeholder="Để trống để sử dụng thư mục mặc định"
							className="flex-1"
						/>
						<Button
							onClick={handleSelectDirectory}
							variant="outline"
							size="icon"
							title="Chọn thư mục"
						>
							<FolderOpen className="h-4 w-4" />
						</Button>
					</div>
					{!localPath && (
						<p className="text-muted-foreground text-xs">
							Mặc định: ~/.local/share/reverse-game-toolkit/tools
							(mỗi tool trong folder riêng)
						</p>
					)}
					{localPath && (
						<div className="space-y-1">
							<p className="text-muted-foreground text-xs">
								Tools sẽ được lưu tại: {localPath}
							</p>
							<p className="text-muted-foreground text-xs">
								Ví dụ: {localPath}
								/AssetRipper/AssetRipper.GUI.Free
							</p>
						</div>
					)}
				</div>
			</CardContent>
		</Card>
	);
}
