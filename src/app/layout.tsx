import { DependencyWrapper } from "@/components/dependency-wrapper";
import Providers from "@/components/providers";
import { Toaster } from "@/components/ui/sonner";
import "@/styles/globals.css";
import type { Metadata, Viewport } from "next";
import { Geist, Geist_Mono } from "next/font/google";

export const metadata: Metadata = {
	title: "GameForge Toolkit",
	description: "Multi-game Android asset management, analysis and reverse engineering toolkit",
	applicationName: "GameForge Toolkit",
	keywords: [
		"Reverse Engineering",
		"Android",
		"Game Assets",
		"Toolkit",
		"Unity",
		"Il2cpp",
		"GameForge",
	],
	authors: [{ name: "nowl" }],
	creator: "nowl",
};

export const viewport: Viewport = {
	themeColor: [{ media: "(prefers-color-scheme: dark)", color: "#0a0a0a" }],
	width: "device-width",
	initialScale: 1,
	maximumScale: 1,
	userScalable: false,
};

const geistSans = Geist({
	variable: "--font-geist-sans",
	subsets: ["latin"],
});

const geistMono = Geist_Mono({
	variable: "--font-geist-mono",
	subsets: ["latin"],
});

export default function RootLayout({
	children,
}: Readonly<{
	children: React.ReactNode;
}>) {
	return (
		<html lang="vi" className="dark" suppressHydrationWarning>
			<body className={`${geistSans.variable} ${geistMono.variable} relative w-full antialiased`}>
				<Providers>
					<DependencyWrapper>
						<div className="flex min-h-dvh flex-col">
							<main className="flex-1 overflow-auto">{children}</main>
						</div>
					</DependencyWrapper>
					<Toaster position="bottom-right" richColors expand={false} closeButton duration={4000} />
				</Providers>
			</body>
		</html>
	);
}
