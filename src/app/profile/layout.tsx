"use client";

import { Button } from "@/components/ui/button";
import { ArrowLeft } from "lucide-react";
import { useRouter } from "next/navigation";

export default function ProfileLayout({ children }: { children: React.ReactNode }) {
	const router = useRouter();

	return (
		<div className="relative flex min-h-screen flex-col bg-background">
			{/* Top bar */}
			<div className="sticky top-0 z-10 flex h-14 items-center gap-3 border-b bg-background/80 px-6 backdrop-blur-sm">
				<Button variant="ghost" size="icon" className="size-8" onClick={() => router.back()}>
					<ArrowLeft className="size-4" />
				</Button>
				<span className="text-sm font-semibold">Profile Setup</span>
			</div>

			{/* Content */}
			<div className="flex flex-1 items-start justify-center px-6 py-10">
				<div className="w-full max-w-xl">{children}</div>
			</div>
		</div>
	);
}
