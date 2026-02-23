import { CogIcon, FolderCog } from "lucide-react";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { ToolsDirectorySelector } from "@/components/tools-directory-selector";
import { Button } from "@/components/ui/button";
import {
	Dialog,
	DialogContent,
	DialogDescription,
	DialogHeader,
	DialogTitle,
	DialogTrigger,
} from "@/components/ui/dialog";
import {
	DropdownMenu,
	DropdownMenuContent,
	DropdownMenuGroup,
	DropdownMenuItem,
	DropdownMenuLabel,
	DropdownMenuPortal,
	DropdownMenuRadioGroup,
	DropdownMenuRadioItem,
	DropdownMenuSeparator,
	DropdownMenuShortcut,
	DropdownMenuSub,
	DropdownMenuSubContent,
	DropdownMenuSubTrigger,
	DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";

const locales = [
	{ code: "vi", name: "Tiếng Việt", flag: <span className="text-lg">🇻🇳</span> },
	{ code: "en", name: "English", flag: <span className="text-lg">🇺🇸</span> },
];

export default function Setting() {
	const [toolsDirDialogOpen, setToolsDirDialogOpen] = useState(false);

	return (
		<div className="text-muted-foreground mt-auto p-2 text-center text-xs">
			<DropdownMenu>
				<DropdownMenuTrigger asChild>
					<Button variant="ghost" className="size-8 rounded-full p-0">
						<CogIcon className="size-6" />
					</Button>
				</DropdownMenuTrigger>
				<DropdownMenuContent className="w-56" align="start">
					<DropdownMenuLabel>Account (Coming soon...)</DropdownMenuLabel>
					<DropdownMenuGroup>
						<DropdownMenuItem disabled>
							Profile
							<DropdownMenuShortcut>⇧⌘P</DropdownMenuShortcut>
						</DropdownMenuItem>
						<DropdownMenuItem disabled>
							Settings
							<DropdownMenuShortcut>⌘S</DropdownMenuShortcut>
						</DropdownMenuItem>
						<DropdownMenuItem disabled>
							Keyboard shortcuts
							<DropdownMenuShortcut>⌘K</DropdownMenuShortcut>
						</DropdownMenuItem>
					</DropdownMenuGroup>
					<DropdownMenuSeparator />
					<DropdownMenuGroup>
						<Dialog open={toolsDirDialogOpen} onOpenChange={setToolsDirDialogOpen}>
							<DialogTrigger asChild>
								<DropdownMenuItem onSelect={(e) => e.preventDefault()}>
									<FolderCog className="mr-2 h-4 w-4" />
									Tools Directory
								</DropdownMenuItem>
							</DialogTrigger>
							<DialogContent className="max-w-2xl">
								<DialogHeader>
									<DialogTitle>Cấu hình thư mục Tools</DialogTitle>
									<DialogDescription>
										Thay đổi nơi lưu trữ các công cụ cần thiết cho ứng dụng
									</DialogDescription>
								</DialogHeader>
								<ToolsDirectorySelector onSelected={() => setToolsDirDialogOpen(false)} />
							</DialogContent>
						</Dialog>
						<DropdownMenuSub>
							<DropdownMenuSubTrigger>Language</DropdownMenuSubTrigger>
							<DropdownMenuPortal>
								<LanguageSwitcher />
							</DropdownMenuPortal>
						</DropdownMenuSub>
					</DropdownMenuGroup>
					<DropdownMenuSeparator />
					<DropdownMenuItem disabled>
						Log out
						<DropdownMenuShortcut>⇧⌘Q</DropdownMenuShortcut>
					</DropdownMenuItem>
				</DropdownMenuContent>
			</DropdownMenu>
		</div>
	);
}

export function LanguageSwitcher() {
	const { i18n } = useTranslation();

	const handleLanguageChange = (newLocale: string) => {
		i18n.changeLanguage(newLocale);
	};

	return (
		<DropdownMenuSubContent asChild>
			<DropdownMenuRadioGroup value={i18n.language} onValueChange={handleLanguageChange}>
				{locales.map((locale) => (
					<DropdownMenuRadioItem key={locale.code} value={locale.code}>
						<span className="flex items-center gap-2">
							{locale.flag} {locale.name}
						</span>
					</DropdownMenuRadioItem>
				))}
			</DropdownMenuRadioGroup>
		</DropdownMenuSubContent>
	);
}
