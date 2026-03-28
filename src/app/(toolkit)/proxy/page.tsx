"use client";

import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { save } from "@tauri-apps/plugin-dialog";
import {
	Activity,
	Copy,
	Download,
	Globe,
	Loader2,
	Play,
	RotateCcw,
	Search,
	Send,
	Square,
	X,
} from "lucide-react";
import { QRCodeSVG } from "qrcode.react";
import { useEffect, useState } from "react";
import { toast } from "sonner";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
	Card,
	CardContent,
	CardDescription,
	CardHeader,
	CardTitle,
} from "@/components/ui/card";
import {
	Dialog,
	DialogContent,
	DialogDescription,
	DialogTitle,
} from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import {
	ResizableHandle,
	ResizablePanel,
	ResizablePanelGroup,
} from "@/components/ui/resizable";
import { Switch } from "@/components/ui/switch";
import {
	Table,
	TableBody,
	TableCell,
	TableHead,
	TableHeader,
	TableRow,
} from "@/components/ui/table";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { Textarea } from "@/components/ui/textarea";
import type { CapturedRequest, ProxyConfig, ProxyStatus } from "@/types/proxy";

export default function ProxyPage() {
	const [status, setStatus] = useState<ProxyStatus | null>(null);
	const [config, setConfig] = useState<ProxyConfig>({
		port: 8888,
		host: "0.0.0.0",
		enable_https: true,
	});
	const [requests, setRequests] = useState<CapturedRequest[]>([]);
	const [loading, setLoading] = useState(false);
	const [selectedRequest, setSelectedRequest] =
		useState<CapturedRequest | null>(null);
	const [searchQuery, setSearchQuery] = useState("");
	const [activeTab, setActiveTab] = useState("headers");
	const [rawView, setRawView] = useState(false);
	const [hideConnect, setHideConnect] = useState(true);
	const [decryptedBody, setDecryptedBody] = useState<string | null>(null);
	const [decrypting, setDecrypting] = useState(false);
	const [decryptedRequestBody, setDecryptedRequestBody] = useState<
		string | null
	>(null);
	const [decryptingRequest, setDecryptingRequest] = useState(false);

	// Resend modal state
	const [resendModalOpen, setResendModalOpen] = useState(false);
	const [resendUrl, setResendUrl] = useState("");
	const [resendMethod, setResendMethod] = useState("POST");
	const [resendHeaders, setResendHeaders] = useState("");
	const [resendBody, setResendBody] = useState("");
	const [resending, setResending] = useState(false);
	const [resendResponse, setResendResponse] = useState<{
		status: number;
		headers: string;
		body: string;
	} | null>(null);

	// biome-ignore lint/correctness/useExhaustiveDependencies: loadRequests and loadStatus are hoisted function declarations, only run on mount
	useEffect(() => {
		// Load initial status and sync with backend
		const initializeProxy = async () => {
			await loadStatus();

			// If proxy is running, load captured requests
			const currentStatus = await invoke<ProxyStatus | null>(
				"proxy_get_status",
			);
			if (currentStatus?.running) {
				console.log(
					"[ProxyPage] Proxy is already running, loading requests...",
				);
				await loadRequests();
			}
		};

		void initializeProxy();

		// Listen for captured requests
		const setupListener = async () => {
			console.log(
				"[ProxyPage] Setting up listener for request:captured events",
			);
			const unlisten = await listen<CapturedRequest>(
				"request:captured",
				(event) => {
					console.log(
						"[ProxyPage] Received captured request:",
						event.payload,
					);
					setRequests((prev) => {
						// Deduplicate: check if request with same ID already exists
						const exists = prev.some(
							(req) => req.id === event.payload.id,
						);
						if (exists) {
							console.log(
								"[ProxyPage] Skipping duplicate request ID:",
								event.payload.id,
							);
							return prev;
						}
						return [event.payload, ...prev].slice(0, 100);
					});
				},
			);
			console.log("[ProxyPage] Listener setup complete");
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

	// Reset decrypted body when changing request
	useEffect(() => {
		setDecryptedBody(null);
		setDecryptedRequestBody(null);
	}, []);

	async function loadStatus() {
		try {
			const s = await invoke<ProxyStatus | null>("proxy_get_status");
			setStatus(s);
		} catch (error) {
			console.error("Failed to load proxy status:", error);
		}
	}

	async function loadRequests() {
		console.log("[ProxyPage] Loading requests from database...");
		try {
			const reqs = await invoke<CapturedRequest[]>("proxy_get_requests", {
				filter: null,
			});
			console.log(
				"[ProxyPage] Loaded",
				reqs.length,
				"requests from database",
			);
			if (reqs.length > 0) {
				console.log("[ProxyPage] First request:", reqs[0]);
			}
			setRequests(reqs);
		} catch (error) {
			console.error("Failed to load requests:", error);
		}
	}

	async function startProxy() {
		setLoading(true);
		try {
			const s = await invoke<ProxyStatus>("proxy_start", {
				appHandle: null,
				config,
			});
			setStatus(s);
			toast.success("Proxy started", {
				description: `Listening on port ${s.port}`,
			});
			await loadRequests();
		} catch (error) {
			toast.error("Failed to start proxy", {
				description:
					error instanceof Error ? error.message : String(error),
			});
		} finally {
			setLoading(false);
		}
	}

	async function stopProxy() {
		setLoading(true);
		try {
			await invoke("proxy_stop");
			setStatus(null);
			toast.success("Proxy stopped");
		} catch (error) {
			toast.error("Failed to stop proxy", {
				description:
					error instanceof Error ? error.message : String(error),
			});
		} finally {
			setLoading(false);
		}
	}

	async function clearRequests() {
		try {
			await invoke("proxy_clear_requests");
			setRequests([]);
			toast.success("Requests cleared");
		} catch (_error) {
			toast.error("Failed to clear requests");
		}
	}

	async function handleDecrypt() {
		if (!selectedRequest?.response_body) {
			toast.error("No response body to decrypt");
			return;
		}

		setDecrypting(true);
		try {
			// Game API responses may be hex-encoded encrypted data
			const result = await invoke<string>("decrypt_hex", {
				ciphertext: selectedRequest.response_body,
			});

			// Try to format as JSON if possible
			try {
				const parsed = JSON.parse(result);
				setDecryptedBody(JSON.stringify(parsed, null, 2));
			} catch {
				// Not JSON, use raw text
				setDecryptedBody(result);
			}
			toast.success("Decrypted successfully");
		} catch (error) {
			console.error("Decrypt error:", error);
			// If decrypt fails, try to show as plain text or JSON
			try {
				const parsed = JSON.parse(selectedRequest.response_body);
				setDecryptedBody(JSON.stringify(parsed, null, 2));
				toast.info("Response is not encrypted (plain text JSON)");
			} catch {
				setDecryptedBody(selectedRequest.response_body);
				toast.info("Response is not encrypted (plain text)");
			}
		} finally {
			setDecrypting(false);
		}
	}

	async function handleDecryptRequest() {
		if (!selectedRequest?.request_body) {
			toast.error("No request body to decrypt");
			return;
		}

		setDecryptingRequest(true);
		try {
			// Game API request bodies may be hex-encoded encrypted data
			const result = await invoke<string>("decrypt_hex", {
				ciphertext: selectedRequest.request_body,
			});

			// Try to format as JSON if possible
			try {
				const parsed = JSON.parse(result);
				setDecryptedRequestBody(JSON.stringify(parsed, null, 2));
			} catch {
				// Not JSON, use raw text
				setDecryptedRequestBody(result);
			}
			toast.success("Request body decrypted successfully");
		} catch (error) {
			console.error("Decrypt request body error:", error);
			// If decrypt fails, try to show as plain text or JSON
			try {
				const parsed = JSON.parse(selectedRequest.request_body);
				setDecryptedRequestBody(JSON.stringify(parsed, null, 2));
				toast.info("Request body is not encrypted (plain text JSON)");
			} catch {
				setDecryptedRequestBody(selectedRequest.request_body);
				toast.info("Request body is not encrypted (plain text)");
			}
		} finally {
			setDecryptingRequest(false);
		}
	}

	function openResendModal(request: CapturedRequest) {
		// Prepare headers (exclude pseudo-headers and sensitive ones)
		const headers: Record<string, string> = {};
		const skipHeaders = ["host", "content-length", "connection"];

		for (const [key, value] of Object.entries(request.request_headers)) {
			const keyLower = key.toLowerCase();
			if (!skipHeaders.includes(keyLower) && !keyLower.startsWith(":")) {
				headers[key] = value;
			}
		}

		setResendUrl(request.url);
		setResendMethod(request.method);
		setResendHeaders(JSON.stringify(headers, null, 2));
		setResendBody(request.request_body || "");
		setResendResponse(null);
		setResendModalOpen(true);
	}

	async function handleResend() {
		setResending(true);
		setResendResponse(null);

		try {
			// Parse headers
			let headers: Record<string, string> = {};
			try {
				headers = JSON.parse(resendHeaders);
			} catch (_e) {
				toast.error("Invalid JSON in headers");
				return;
			}

			// Use Tauri command to bypass CORS
			const result = await invoke<{
				status: number;
				headers: Record<string, string>;
				body: string;
				duration: number;
			}>("proxy_resend_request", {
				method: resendMethod,
				url: resendUrl,
				headers,
				body: resendBody || null,
			});

			let responseBody = result.body;

			// Try to decrypt if it looks like encrypted hex
			if (
				responseBody.length > 0 &&
				/^[0-9a-fA-F]+$/.test(responseBody)
			) {
				try {
					const decrypted = await invoke<string>("decrypt_hex", {
						ciphertext: responseBody,
					});

					// Try to format as JSON
					try {
						const parsed = JSON.parse(decrypted);
						responseBody = JSON.stringify(parsed, null, 2);
					} catch {
						responseBody = decrypted;
					}
				} catch {
					// Decryption failed, keep original
				}
			} else {
				// Try to format as JSON
				try {
					const parsed = JSON.parse(responseBody);
					responseBody = JSON.stringify(parsed, null, 2);
				} catch {
					// Not JSON, keep as is
				}
			}

			setResendResponse({
				status: result.status,
				headers: JSON.stringify(result.headers, null, 2),
				body: responseBody,
			});

			toast.success(`Request completed in ${result.duration}ms`, {
				description: `Status: ${result.status}`,
			});
		} catch (error) {
			toast.error("Request failed", {
				description:
					error instanceof Error ? error.message : String(error),
			});
		} finally {
			setResending(false);
		}
	}

	async function downloadCert() {
		try {
			const certPath = await invoke<string>("proxy_get_cert_path");
			
			// Open save dialog to let user choose where to save
			const savePath = await save({
				defaultPath: "rootCA.crt",
				filters: [
					{ name: "Certificate", extensions: ["crt", "pem", "cer"] },
					{ name: "All Files", extensions: ["*"] },
				],
			});
			
			if (savePath) {
				// Read certificate using existing Tauri command and write to chosen location
				const certContent = await invoke<string>("read_text_file", { path: certPath });
				await invoke("write_text_file", { path: savePath, content: certContent });
				toast.success("Certificate saved", {
					description: savePath,
				});
			}
		} catch (error) {
			console.error("Failed to download certificate:", error);
			// Fallback: just show the path for manual copy
			try {
				const certPath = await invoke<string>("proxy_get_cert_path");
				toast.info("Certificate location", {
					description: `Copy from: ${certPath}`,
					duration: 10000,
				});
			} catch {
				toast.error("Failed to get certificate path");
			}
		}
	}

	const filteredRequests = requests.filter((req) => {
		// Filter out CONNECT requests if hideConnect is true
		if (hideConnect && req.method === "CONNECT") return false;

		if (!searchQuery) return true;
		const query = searchQuery.toLowerCase();
		return (
			req.url.toLowerCase().includes(query) ||
			req.host.toLowerCase().includes(query) ||
			req.method.toLowerCase().includes(query) ||
			req.path.toLowerCase().includes(query)
		);
	});

	const getStatusColor = (status: number) => {
		if (status >= 200 && status < 300) return "text-green-600";
		if (status >= 300 && status < 400) return "text-blue-600";
		if (status >= 400 && status < 500) return "text-orange-600";
		if (status >= 500) return "text-red-600";
		return "text-gray-600";
	};

	const formatBytes = (bytes: number) => {
		if (bytes === 0) return "0 B";
		const k = 1024;
		const sizes = ["B", "KB", "MB", "GB"];
		const i = Math.floor(Math.log(bytes) / Math.log(k));
		return `${Math.round((bytes / k ** i) * 10) / 10} ${sizes[i]}`;
	};

	console.log(status);

	return (
		<div className="flex min-h-screen flex-col">
			{/* Top Bar */}
			<div className="bg-background border-b px-6 py-4">
				<div className="flex items-center justify-between">
					<div className="flex items-center gap-4">
						<h2 className="text-xl font-semibold">MITM Proxy</h2>
						{status?.running ? (
							<>
								<div className="flex items-center gap-2">
									<Badge variant="default" className="gap-1">
										<Activity className="size-3 animate-pulse" />
										Running
									</Badge>
									<span className="text-muted-foreground text-sm">
										{status.local_ip}:{status.port}
									</span>
								</div>
								<Button
									onClick={stopProxy}
									disabled={loading}
									variant="destructive"
									size="sm"
								>
									{loading ? (
										<>
											<Loader2 className="mr-2 size-4 animate-spin" />
											Stopping...
										</>
									) : (
										<>
											<Square className="mr-2 size-4" />
											Stop
										</>
									)}
								</Button>
							</>
						) : (
							<Badge variant="outline" className="gap-1">
								<Globe className="size-3" />
								Stopped
							</Badge>
						)}
					</div>
					<div className="flex items-center gap-2">
						<span className="text-muted-foreground text-sm">
							{filteredRequests.length} / {requests.length}{" "}
							requests
						</span>
						<Button
							onClick={clearRequests}
							variant="outline"
							size="sm"
						>
							Clear All
						</Button>
					</div>
				</div>
			</div>

			{/* Running Info Panel */}
			{status?.running && (
				<div className="border-b bg-blue-50 px-6 py-4 dark:bg-blue-950/20">
					<div className="mx-auto max-w-4xl">
						<div className="grid gap-4 md:grid-cols-3">
							<div className="flex items-start gap-3">
								<div className="rounded-lg bg-blue-100 p-2 dark:bg-blue-900/50">
									<Globe className="size-5 text-blue-600 dark:text-blue-400" />
								</div>
								<div className="space-y-1">
									<p className="text-xs font-medium text-slate-600 dark:text-slate-400">
										Proxy Address
									</p>
									<p className="font-mono text-sm font-semibold text-slate-900 dark:text-slate-100">
										{status.local_ip}:{status.port}
									</p>
									<p className="text-xs text-slate-500 dark:text-slate-400">
										Configure this in device Wi-Fi settings
									</p>
								</div>
							</div>

							<div className="flex items-start gap-3">
								<div className="rounded-lg bg-green-100 p-2 dark:bg-green-900/50">
									<Download className="size-5 text-green-600 dark:text-green-400" />
								</div>
								<div className="space-y-1">
									<p className="text-xs font-medium text-slate-600 dark:text-slate-400">
										Certificate
									</p>
									<p className="font-mono text-xs text-blue-600 dark:text-blue-400">
										{status.cert_download_url}
									</p>
									<p className="text-xs text-slate-500 dark:text-slate-400">
										Visit this URL from device browser
									</p>
								</div>
							</div>

							<div className="flex items-start gap-3">
								<div className="rounded-lg bg-purple-100 p-2 dark:bg-purple-900/50">
									<Activity className="size-5 text-purple-600 dark:text-purple-400" />
								</div>
								<div className="space-y-1">
									<p className="text-xs font-medium text-slate-600 dark:text-slate-400">
										Status
									</p>
									<p className="text-sm font-semibold text-green-600 dark:text-green-400">
										Active & Capturing
									</p>
									<p className="text-xs text-slate-500 dark:text-slate-400">
										{requests.length} requests captured
									</p>
								</div>
							</div>
						</div>
					</div>
				</div>
			)}

			{/* Setup Panel (chỉ hiện khi stopped) */}
			{!status?.running && (
				<div className="border-b p-6">
					<div className="mx-auto grid max-w-4xl items-center justify-center gap-6 lg:grid-cols-2">
						{/* Proxy Control */}
						<Card>
							<CardHeader>
								<CardTitle>Configuration</CardTitle>
								<CardDescription>
									Setup proxy server
								</CardDescription>
							</CardHeader>
							<CardContent className="space-y-4">
								<div className="space-y-2">
									<Label htmlFor="port">Port</Label>
									<Input
										id="port"
										type="number"
										value={config.port}
										onChange={(e) =>
											setConfig({
												...config,
												port: parseInt(
													e.target.value,
													10,
												),
											})
										}
									/>
								</div>

								<div className="flex items-center justify-between">
									<Label htmlFor="https">
										Enable HTTPS (MITM)
									</Label>
									<Switch
										id="https"
										checked={config.enable_https}
										onCheckedChange={(checked) =>
											setConfig({
												...config,
												enable_https: checked,
											})
										}
									/>
								</div>

								<Button
									onClick={startProxy}
									disabled={loading}
									className="w-full"
								>
									{loading ? (
										<>
											<Loader2 className="mr-2 size-4 animate-spin" />
											Starting...
										</>
									) : (
										<>
											<Play className="mr-2 size-4" />
											Start Proxy
										</>
									)}
								</Button>
							</CardContent>
						</Card>

						{/* Certificate */}
						<Card>
							<CardHeader>
								<CardTitle>Certificate Setup</CardTitle>
								<CardDescription>
									Install CA certificate on your device
								</CardDescription>
							</CardHeader>
							<CardContent className="space-y-4">
								<div className="space-y-2 text-sm">
									<p className="font-medium">
										Installation Steps:
									</p>
									<ol className="text-muted-foreground list-inside list-decimal space-y-1 text-xs">
										<li>Start the proxy server</li>
										<li>Configure device proxy settings</li>
										<li>
											Download certificate via QR code
										</li>
										<li>Install certificate on device</li>
									</ol>
								</div>

								<Button
									onClick={downloadCert}
									variant="outline"
									className="w-full"
								>
									<Download className="mr-2 size-4" />
									Get Certificate Path
								</Button>
							</CardContent>
						</Card>
					</div>
				</div>
			)}

			{/* Certificate QR (chỉ hiện khi running) */}
			{status?.running && status.cert_download_url && (
				<div className="bg-muted/30 border-b px-6 py-4">
					<div className="flex items-center gap-6">
						<QRCodeSVG
							value={status.cert_download_url}
							size={80}
							level="H"
							marginSize={0}
							className="rounded border-2 border-white bg-white p-1"
						/>
						<div className="flex-1">
							<p className="text-sm font-medium">
								Certificate Installation
							</p>
							<p className="text-muted-foreground text-xs">
								Scan QR code to download CA certificate, then
								install it on your device. Configure proxy to{" "}
								{status.local_ip}:{status.port}
							</p>
						</div>
						<Button
							onClick={downloadCert}
							variant="outline"
							size="sm"
						>
							<Download className="mr-2 size-4" />
							Download
						</Button>
					</div>
				</div>
			)}

			{/* Network Table */}
			{status && (
				<ResizablePanelGroup
					direction="horizontal"
					className="flex gap-2 p-6"
				>
					{/* Requests List */}
					<ResizablePanel minSize={40} id="table">
						<Card className="flex flex-1 flex-col overflow-hidden p-0">
							<CardHeader className="border-b p-4">
								<div className="flex items-center gap-4">
									<div className="relative flex-1">
										<Search className="text-muted-foreground absolute top-1/2 left-3 size-4 -translate-y-1/2" />
										<Input
											type="text"
											placeholder="Filter by URL, domain, method..."
											value={searchQuery}
											onChange={(e) =>
												setSearchQuery(e.target.value)
											}
											className="h-9 pr-8 pl-9"
										/>
										{searchQuery && (
											<button
												type="button"
												onClick={() =>
													setSearchQuery("")
												}
												className="text-muted-foreground hover:text-foreground absolute top-1/2 right-2 -translate-y-1/2 cursor-pointer transition-colors duration-200"
											>
												<X className="size-4" />
											</button>
										)}
									</div>
									<Button
										onClick={() =>
											setHideConnect(!hideConnect)
										}
										variant={
											hideConnect ? "default" : "outline"
										}
										size="sm"
										className="shrink-0"
									>
										{hideConnect ? "Show" : "Hide"} CONNECT
									</Button>
								</div>
							</CardHeader>
							<CardContent className="flex-1 overflow-hidden p-0">
								{filteredRequests.length === 0 ? (
									<div className="text-muted-foreground flex h-full items-center justify-center text-center">
										<div className="space-y-2">
											{requests.length === 0 ? (
												<>
													<Globe className="mx-auto size-12 opacity-20" />
													<p className="text-sm font-medium">
														No requests captured
													</p>
													<p className="text-muted-foreground mb-4 text-xs">
														{status?.running
															? "Configure your device proxy and start browsing"
															: "Start the proxy server to begin capturing"}
													</p>
												</>
											) : (
												<>
													<Search className="mx-auto size-12 opacity-20" />
													<p className="text-sm font-medium">
														No matching requests
													</p>
													<p className="text-muted-foreground text-xs">
														Try a different search
														query
													</p>
												</>
											)}
										</div>
									</div>
								) : (
									<div className="h-full max-h-screen overflow-auto">
										<Table className="w-full" noWrapper>
											<TableHeader className="bg-muted sticky top-0 z-10 text-xs">
												<TableRow>
													<TableHead>
														Status
													</TableHead>
													<TableHead>
														Method
													</TableHead>
													<TableHead>
														Domain
													</TableHead>
													<TableHead>Path</TableHead>
													<TableHead>Type</TableHead>
													<TableHead>Size</TableHead>
													<TableHead>Time</TableHead>
												</TableRow>
											</TableHeader>
											<TableBody className="divide-y text-sm">
												{filteredRequests
													.reverse()
													.map((req, index) => (
														<TableRow
															key={`${req.timestamp}-${req.id}-${index}`}
															onClick={() =>
																setSelectedRequest(
																	req,
																)
															}
															className={`hover:bg-muted/50 cursor-pointer transition-colors duration-200 ${
																selectedRequest?.id ===
																	req.id &&
																selectedRequest?.timestamp ===
																	req.timestamp
																	? "bg-muted/50"
																	: ""
															}`}
														>
															<TableCell
																className={`px-3 py-2.5 text-center font-mono text-xs font-bold ${getStatusColor(req.status)}`}
															>
																{req.status}
															</TableCell>
															<TableCell className="px-3 py-2.5">
																<Badge
																	variant={
																		req.method ===
																		"CONNECT"
																			? "outline"
																			: req.method ===
																				  "GET"
																				? "default"
																				: req.method ===
																					  "POST"
																					? "secondary"
																					: "outline"
																	}
																	className="font-mono text-xs"
																>
																	{req.method}
																</Badge>
															</TableCell>
															<TableCell
																className="text-muted-foreground max-w-xs truncate px-3 py-2.5 text-xs font-medium"
																title={req.host}
															>
																{req.host}
															</TableCell>
															<TableCell
																className="text-muted-foreground max-w-md truncate px-3 py-2.5 text-xs"
																title={req.path}
															>
																{req.path}
															</TableCell>
															<TableCell
																className="text-muted-foreground max-w-32 truncate px-3 py-2.5 text-xs"
																title={
																	req.content_type
																}
															>
																{req.content_type ||
																	"N/A"}
															</TableCell>
															<TableCell className="text-muted-foreground px-3 py-2.5 text-right font-mono text-xs">
																{formatBytes(
																	req.size,
																)}
															</TableCell>
															<TableCell className="text-muted-foreground px-3 py-2.5 text-right font-mono text-xs">
																{req.duration}ms
															</TableCell>
														</TableRow>
													))}
											</TableBody>
										</Table>
									</div>
								)}
							</CardContent>
						</Card>
					</ResizablePanel>

					{/* Request Details Panel */}
					{selectedRequest && (
						<>
							<ResizableHandle withHandle />
							<ResizablePanel id="detail">
								<Card className="sticky bottom-0 flex w-full flex-col">
									<CardHeader className="border-b p-3">
										<div className="flex items-start justify-between gap-2">
											<div className="min-w-0 flex-1">
												<div className="mb-2 flex items-center gap-2">
													<Badge
														variant="outline"
														className="text-xs"
													>
														{selectedRequest.method}
													</Badge>
													<span
														className={`font-mono text-xs font-bold ${getStatusColor(selectedRequest.status)}`}
													>
														{selectedRequest.status}
													</span>
												</div>
												<p className="text-sm font-medium break-all">
													{selectedRequest.host}
												</p>
												<p className="text-muted-foreground mt-1 text-xs break-all">
													{selectedRequest.path}
												</p>
											</div>
											<Button
												onClick={() =>
													setSelectedRequest(null)
												}
												variant="ghost"
												size="icon"
												className="size-7 shrink-0"
											>
												<X className="size-4" />
											</Button>
										</div>
										{/* Action Buttons */}
										<div className="mt-3 flex gap-2">
											<Button
												variant="outline"
												size="sm"
												className="h-8 flex-1 text-xs"
												onClick={() =>
													openResendModal(
														selectedRequest,
													)
												}
											>
												<RotateCcw className="mr-1 size-3" />
												Resend
											</Button>
										</div>
									</CardHeader>
									{/* Tabs Navigation */}
									<Tabs
										value={activeTab}
										onValueChange={setActiveTab}
										className="flex flex-1 flex-col overflow-hidden"
									>
										<div className="border-b px-3">
											<TabsList className="h-9 w-full justify-start bg-transparent p-0">
												<TabsTrigger
													value="headers"
													className="data-[state=active]:border-primary h-9 rounded-none border-b-2 px-3 text-xs data-[state=active]:bg-transparent"
												>
													Headers
												</TabsTrigger>
												<TabsTrigger
													value="request"
													className="data-[state=active]:border-primary h-9 rounded-none border-b-2 px-3 text-xs data-[state=active]:bg-transparent"
												>
													Request
												</TabsTrigger>
												<TabsTrigger
													value="response"
													className="data-[state=active]:border-primary h-9 rounded-none border-b-2 px-3 text-xs data-[state=active]:bg-transparent"
												>
													Response
												</TabsTrigger>
												<TabsTrigger
													value="timing"
													className="data-[state=active]:border-primary h-9 rounded-none border-b-2 px-3 text-xs data-[state=active]:bg-transparent"
												>
													Timing
												</TabsTrigger>
											</TabsList>
										</div>
										{/* Headers Tab */}
										<TabsContent
											value="headers"
											className="mt-0 flex-1 space-y-4 overflow-auto p-4"
										>
											{/* Toggle Raw View */}
											<div className="flex items-center justify-between">
												<p className="text-muted-foreground text-xs font-semibold uppercase">
													General
												</p>
												<Button
													variant="ghost"
													size="sm"
													className="h-6 px-2 text-xs"
													onClick={() =>
														setRawView(!rawView)
													}
												>
													{rawView
														? "Formatted"
														: "Raw"}
												</Button>
											</div>
											{/* General Info */}
											<div className="bg-muted/30 space-y-1.5 rounded p-3 text-xs">
												<div className="flex">
													<span className="text-muted-foreground w-32 shrink-0">
														Request URL:
													</span>
													<span className="font-mono break-all">
														{selectedRequest.url}
													</span>
												</div>
												<div className="flex">
													<span className="text-muted-foreground w-32 shrink-0">
														Request Method:
													</span>
													<span className="font-mono">
														{selectedRequest.method}
													</span>
												</div>
												<div className="flex">
													<span className="text-muted-foreground w-32 shrink-0">
														Status Code:
													</span>
													<span
														className={`font-mono font-semibold ${getStatusColor(selectedRequest.status)}`}
													>
														{selectedRequest.status}
													</span>
												</div>
												<div className="flex">
													<span className="text-muted-foreground w-32 shrink-0">
														Content-Type:
													</span>
													<span className="font-mono break-all">
														{selectedRequest.content_type ||
															"N/A"}
													</span>
												</div>
											</div>
											{/* Response Headers */}
											<div>
												<p className="text-muted-foreground mb-2 text-xs font-semibold uppercase">
													Response Headers (
													{
														Object.keys(
															selectedRequest.response_headers,
														).length
													}
													)
												</p>
												{rawView ? (
													<pre className="bg-muted/30 max-h-64 overflow-auto rounded p-3 font-mono text-xs">
														{JSON.stringify(
															selectedRequest.response_headers,
															null,
															2,
														)}
													</pre>
												) : (
													<div className="bg-muted/30 max-h-64 space-y-1 overflow-auto rounded p-3 text-xs">
														{Object.entries(
															selectedRequest.response_headers,
														).map(
															([key, value]) => (
																<div
																	key={key}
																	className="flex"
																>
																	<span className="text-muted-foreground w-40 shrink-0 font-medium">
																		{key}:
																	</span>
																	<span className="font-mono break-all">
																		{String(
																			value,
																		)}
																	</span>
																</div>
															),
														)}
													</div>
												)}
											</div>
											{/* Request Headers */}
											<div>
												<p className="text-muted-foreground mb-2 text-xs font-semibold uppercase">
													Request Headers (
													{
														Object.keys(
															selectedRequest.request_headers,
														).length
													}
													)
												</p>
												{rawView ? (
													<pre className="bg-muted/30 max-h-64 overflow-auto rounded p-3 font-mono text-xs">
														{JSON.stringify(
															selectedRequest.request_headers,
															null,
															2,
														)}
													</pre>
												) : (
													<div className="bg-muted/30 max-h-64 space-y-1 overflow-auto rounded p-3 text-xs">
														{Object.entries(
															selectedRequest.request_headers,
														).map(
															([key, value]) => (
																<div
																	key={key}
																	className="flex"
																>
																	<span className="text-muted-foreground w-40 shrink-0 font-medium">
																		{key}:
																	</span>
																	<span className="font-mono break-all">
																		{String(
																			value,
																		)}
																	</span>
																</div>
															),
														)}
													</div>
												)}
											</div>
										</TabsContent>
										{/* Request Tab */}
										<TabsContent
											value="request"
											className="mt-0 flex-1 space-y-4 overflow-auto p-4"
										>
											{selectedRequest.method ===
												"CONNECT" && (
												<div className="bg-muted/30 rounded p-3 text-xs">
													<p className="text-muted-foreground">
														ℹ️{" "}
														<strong>CONNECT</strong>{" "}
														requests establish HTTPS
														tunnels. Actual request
														data is captured separately
														in subsequent HTTPS requests.
													</p>
												</div>
											)}
											<div>
												<div className="mb-2 flex items-center justify-between">
													<p className="text-muted-foreground text-xs font-semibold uppercase">
														Request Headers
													</p>
													<span className="text-muted-foreground text-xs">
														(
														{
															Object.keys(
																selectedRequest.request_headers,
															).length
														}
														)
													</span>
												</div>
												{Object.keys(
													selectedRequest.request_headers,
												).length > 0 ? (
													<pre className="bg-muted/30 max-h-48 overflow-auto rounded p-3 font-mono text-xs">
														{JSON.stringify(
															selectedRequest.request_headers,
															null,
															2,
														)}
													</pre>
												) : (
													<div className="bg-muted/30 text-muted-foreground rounded p-3 text-center text-xs">
														No request headers
													</div>
												)}
											</div>
											{selectedRequest.request_body && (
												<div>
													<div className="mb-2 flex items-center justify-between">
														<p className="text-muted-foreground text-xs font-semibold uppercase">
															Request Body
														</p>
														<Button
															onClick={
																handleDecryptRequest
															}
															disabled={
																decryptingRequest
															}
															variant="outline"
															size="sm"
															className="h-7 text-xs"
														>
															{decryptingRequest ? (
																<>
																	<Loader2 className="mr-1 size-3 animate-spin" />
																	Giải mã...
																</>
															) : (
																"🔓 Giải mã Request"
															)}
														</Button>
													</div>
													<pre className="bg-muted/30 max-h-64 overflow-auto rounded p-3 font-mono text-xs">
														{
															selectedRequest.request_body
														}
													</pre>
													{decryptedRequestBody && (
														<div className="mt-3">
															<div className="mb-2 flex items-center justify-between">
																<p className="text-xs font-semibold text-blue-600 uppercase dark:text-blue-400">
																	✓ Decrypted
																	Request Body
																</p>
																<div className="flex gap-2">
																	<Button
																		onClick={async () => {
																			try {
																				await navigator.clipboard.writeText(
																					decryptedRequestBody,
																				);
																				toast.success(
																					"Copied to clipboard",
																				);
																			} catch (_error) {
																				toast.error(
																					"Failed to copy",
																				);
																			}
																		}}
																		variant="ghost"
																		size="sm"
																		className="h-6 cursor-pointer text-xs transition-colors duration-200 hover:bg-blue-50 dark:hover:bg-blue-950/20"
																	>
																		<Copy className="mr-1 size-3" />
																		Copy
																	</Button>
																	<Button
																		onClick={() =>
																			setDecryptedRequestBody(
																				null,
																			)
																		}
																		variant="ghost"
																		size="sm"
																		className="h-6 cursor-pointer text-xs transition-colors duration-200 hover:bg-red-50 dark:hover:bg-red-950/20"
																	>
																		<X className="mr-1 size-3" />
																		Close
																	</Button>
																</div>
															</div>
															<pre className="max-h-96 overflow-auto rounded border-2 border-blue-500/20 bg-blue-50/50 p-3 font-mono text-xs wrap-break-word whitespace-pre-wrap dark:bg-blue-950/20">
																{
																	decryptedRequestBody
																}
															</pre>
														</div>
													)}
												</div>
											)}
										</TabsContent>
										{/* Response Tab */}
										<TabsContent
											value="response"
											className="mt-0 flex-1 space-y-4 overflow-auto p-4"
										>
											{selectedRequest.method ===
												"CONNECT" && (
												<div className="bg-muted/30 rounded p-3 text-xs">
													<p className="text-muted-foreground">
														ℹ️{" "}
														<strong>CONNECT</strong>{" "}
														requests establish HTTPS
														tunnels. The actual HTTP
														requests inside the tunnel
														are captured separately
														as regular HTTPS requests.
													</p>
												</div>
											)}
											<div>
												<div className="mb-2 flex items-center justify-between">
													<p className="text-muted-foreground text-xs font-semibold uppercase">
														Response Headers
													</p>
													<span className="text-muted-foreground text-xs">
														(
														{
															Object.keys(
																selectedRequest.response_headers,
															).length
														}
														)
													</span>
												</div>
												{Object.keys(
													selectedRequest.response_headers,
												).length > 0 ? (
													<pre className="bg-muted/30 max-h-48 overflow-auto rounded p-3 font-mono text-xs">
														{JSON.stringify(
															selectedRequest.response_headers,
															null,
															2,
														)}
													</pre>
												) : (
													<div className="bg-muted/30 text-muted-foreground rounded p-3 text-center text-xs">
														No response headers
													</div>
												)}
											</div>
											{selectedRequest.response_body && (
												<div>
													<div className="mb-2 flex items-center justify-between">
														<p className="text-muted-foreground text-xs font-semibold uppercase">
															Response Body
														</p>
														<div className="flex items-center gap-2">
															<Button
																onClick={
																	handleDecrypt
																}
																disabled={
																	decrypting
																}
																variant="outline"
																size="sm"
																className="h-7 text-xs"
															>
																{decrypting ? (
																	<>
																		<Loader2 className="mr-1 size-3 animate-spin" />
																		Giải
																		mã...
																	</>
																) : (
																	"🔓 Phân tích (chỉ hoạt động với API của game)"
																)}
															</Button>
															<span className="text-muted-foreground text-xs">
																{formatBytes(
																	selectedRequest.size,
																)}
															</span>
														</div>
													</div>

													<pre className="bg-muted/30 max-h-96 overflow-auto rounded p-3 font-mono text-xs">
														{
															selectedRequest.response_body
														}
													</pre>
													{decryptedBody && (
														<div className="mt-3">
															<div className="mb-2 flex items-center justify-between">
																<p className="text-xs font-semibold text-green-600 uppercase dark:text-green-400">
																	✓ Decrypted
																	Content
																</p>
																<div className="flex gap-2">
																	<Button
																		onClick={async () => {
																			try {
																				await navigator.clipboard.writeText(
																					decryptedBody,
																				);
																				toast.success(
																					"Copied to clipboard",
																				);
																			} catch (_error) {
																				toast.error(
																					"Failed to copy",
																				);
																			}
																		}}
																		variant="ghost"
																		size="sm"
																		className="h-6 cursor-pointer text-xs transition-colors duration-200 hover:bg-green-50 dark:hover:bg-green-950/20"
																	>
																		<Copy className="mr-1 size-3" />
																		Copy
																	</Button>
																	<Button
																		onClick={() =>
																			setDecryptedBody(
																				null,
																			)
																		}
																		variant="ghost"
																		size="sm"
																		className="h-6 cursor-pointer text-xs transition-colors duration-200 hover:bg-red-50 dark:hover:bg-red-950/20"
																	>
																		<X className="mr-1 size-3" />
																		Close
																	</Button>
																</div>
															</div>
															<pre className="max-h-96 overflow-auto rounded border-2 border-green-500/20 bg-green-50/50 p-3 font-mono text-xs wrap-break-word whitespace-pre-wrap dark:bg-green-950/20">
																{decryptedBody}
															</pre>
														</div>
													)}
												</div>
											)}
										</TabsContent>
										{/* Timing Tab */}
										<TabsContent
											value="timing"
											className="mt-0 flex-1 space-y-4 overflow-auto p-4"
										>
											<div>
												<p className="text-muted-foreground mb-3 text-xs font-semibold uppercase">
													Request Timing
												</p>
												<div className="space-y-3">
													<div className="flex items-center justify-between">
														<span className="text-xs">
															Total Duration:
														</span>
														<span className="font-mono text-xs font-semibold">
															{
																selectedRequest.duration
															}
															ms
														</span>
													</div>
													{/* Timing Waterfall (simplified) */}
													<div className="space-y-2">
														<div className="space-y-1">
															<div className="flex items-center justify-between text-xs">
																<span className="text-muted-foreground">
																	Request sent
																</span>
																<span className="font-mono">
																	0ms
																</span>
															</div>
															<div
																className="h-2 rounded-full bg-blue-500/20"
																style={{
																	width: "100%",
																}}
															/>
														</div>
														<div className="space-y-1">
															<div className="flex items-center justify-between text-xs">
																<span className="text-muted-foreground">
																	Waiting
																	(TTFB)
																</span>
																<span className="font-mono">
																	{Math.round(
																		selectedRequest.duration *
																			0.7,
																	)}
																	ms
																</span>
															</div>
															<div
																className="h-2 rounded-full bg-green-500/20"
																style={{
																	width: "70%",
																}}
															/>
														</div>
														<div className="space-y-1">
															<div className="flex items-center justify-between text-xs">
																<span className="text-muted-foreground">
																	Content
																	Download
																</span>
																<span className="font-mono">
																	{Math.round(
																		selectedRequest.duration *
																			0.3,
																	)}
																	ms
																</span>
															</div>
															<div
																className="h-2 rounded-full bg-purple-500/20"
																style={{
																	width: "30%",
																}}
															/>
														</div>
													</div>
													{/* Additional Info */}
													<div className="bg-muted/30 mt-4 space-y-1.5 rounded p-3 text-xs">
														<div className="flex justify-between">
															<span className="text-muted-foreground">
																Transferred:
															</span>
															<span className="font-mono">
																{formatBytes(
																	selectedRequest.size,
																)}
															</span>
														</div>
														<div className="flex justify-between">
															<span className="text-muted-foreground">
																Resource Size:
															</span>
															<span className="font-mono">
																{formatBytes(
																	selectedRequest.size,
																)}
															</span>
														</div>
													</div>
												</div>
											</div>
										</TabsContent>
									</Tabs>
								</Card>
							</ResizablePanel>
						</>
					)}
				</ResizablePanelGroup>
			)}

			{/* Resend Request Modal */}
			<Dialog open={resendModalOpen} onOpenChange={setResendModalOpen}>
				<DialogContent className="max-w-[80%]! max-h-[80%]!">
					{/* Header */}
					<DialogTitle>Resend Request</DialogTitle>
					<DialogDescription>
						Edit and resend the HTTP request
					</DialogDescription>
					{/* URL Bar - Postman-style */}
					<div className="border-b bg-linear-to-r from-blue-500/5 to-purple-500/5 px-6 py-4">
						<div className="flex items-center gap-3">
							<div className="relative">
								<Input
									value={resendMethod}
									onChange={(e) =>
										setResendMethod(
											e.target.value.toUpperCase(),
										)
									}
									className="h-10 w-24 border-2 border-blue-500/30 bg-blue-500/10 text-center font-mono font-bold text-blue-600 dark:text-blue-400"
								/>
							</div>
							<div className="relative flex-1">
								<Input
									value={resendUrl}
									onChange={(e) =>
										setResendUrl(e.target.value)
									}
									placeholder="https://api.example.com/endpoint"
									className="h-10 border-2 pr-10 font-mono text-sm transition-colors focus:border-blue-500"
								/>
								<Button
									variant="ghost"
									size="icon"
									className="text-muted-foreground hover:text-foreground absolute top-1 right-1 size-8"
									onClick={() => {
										void navigator.clipboard.writeText(
											resendUrl,
										);
										toast.success("URL copied");
									}}
								>
									<Copy className="size-3.5" />
								</Button>
							</div>
							<Button
								onClick={() => void handleResend()}
								disabled={resending}
								size="sm"
								className="h-9 gap-2 px-4"
							>
								{resending ? (
									<>
										<Loader2 className="size-4 animate-spin" />
										Sending...
									</>
								) : (
									<>
										<Send className="size-4" />
										Send
									</>
								)}
							</Button>
						</div>
					</div>

					{/* Content Area - Split View */}
					<div className="grid flex-1 grid-cols-2 divide-x overflow-hidden">
						{/* Left: Request */}
						<div className="flex flex-col overflow-hidden">
							<div className="flex items-center justify-between border-b px-4 py-2">
								<span className="flex items-center gap-2 text-sm font-medium">
									<span className="size-2 rounded-full bg-blue-500" />
									Request
								</span>
							</div>

							<Tabs
								defaultValue="headers"
								className="flex flex-1 flex-col overflow-hidden"
							>
								<TabsList className="mx-4 mt-3 grid h-9 w-fit grid-cols-2 bg-transparent p-0">
									<TabsTrigger
										value="headers"
										className="data-[state=active]:bg-muted h-9 rounded-b-none border-b-2 border-transparent px-4 text-xs data-[state=active]:border-blue-500"
									>
										Headers
									</TabsTrigger>
									<TabsTrigger
										value="body"
										className="data-[state=active]:bg-muted h-9 rounded-b-none border-b-2 border-transparent px-4 text-xs data-[state=active]:border-blue-500"
									>
										Body
									</TabsTrigger>
								</TabsList>

								<TabsContent
									value="headers"
									className="mt-0 flex-1 overflow-auto p-4"
								>
									<Textarea
										value={resendHeaders}
										onChange={(
											e: React.ChangeEvent<HTMLTextAreaElement>,
										) => setResendHeaders(e.target.value)}
										className="bg-muted/30 h-full min-h-[200px] resize-none font-mono text-xs"
										placeholder='{"Content-Type": "application/json", "Authorization": "Bearer ..."}'
									/>
								</TabsContent>

								<TabsContent
									value="body"
									className="mt-0 flex-1 overflow-auto p-4"
								>
									<Textarea
										value={resendBody}
										onChange={(
											e: React.ChangeEvent<HTMLTextAreaElement>,
										) => setResendBody(e.target.value)}
										className="bg-muted/30 h-full min-h-[200px] resize-none font-mono text-xs"
										placeholder='{"key": "value"}'
									/>
								</TabsContent>
							</Tabs>
						</div>

						{/* Right: Response */}
						<div className="flex flex-col overflow-hidden">
							<div className="flex items-center justify-between border-b px-4 py-2">
								<span className="flex items-center gap-2 text-sm font-medium">
									<span
										className={`size-2 rounded-full ${resendResponse ? (resendResponse.status >= 200 && resendResponse.status < 300 ? "bg-green-500" : "bg-red-500") : "bg-gray-400"}`}
									/>
									Response
								</span>
								{resendResponse && (
									<div className="flex items-center gap-2">
										<Badge
											variant="outline"
											className={`font-mono text-xs ${
												resendResponse.status >= 200 &&
												resendResponse.status < 300
													? "border-green-500/50 bg-green-500/10 text-green-600 dark:text-green-400"
													: "border-red-500/50 bg-red-500/10 text-red-600 dark:text-red-400"
											}`}
										>
											{resendResponse.status}
										</Badge>
									</div>
								)}
							</div>

							{resendResponse ? (
								<Tabs
									defaultValue="body"
									className="flex flex-1 flex-col overflow-hidden"
								>
									<TabsList className="mx-4 mt-3 grid h-9 w-fit grid-cols-2 bg-transparent p-0">
										<TabsTrigger
											value="body"
											className="data-[state=active]:bg-muted h-9 rounded-b-none border-b-2 border-transparent px-4 text-xs data-[state=active]:border-green-500"
										>
											Body
										</TabsTrigger>
										<TabsTrigger
											value="headers"
											className="data-[state=active]:bg-muted h-9 rounded-b-none border-b-2 border-transparent px-4 text-xs data-[state=active]:border-green-500"
										>
											Headers
										</TabsTrigger>
									</TabsList>

									<TabsContent
										value="body"
										className="mt-0 flex-1 overflow-auto p-4"
									>
										<pre className="bg-muted/30 h-full min-h-[200px] overflow-auto rounded-md p-3 font-mono text-xs">
											{resendResponse.body ||
												"No response body"}
										</pre>
									</TabsContent>

									<TabsContent
										value="headers"
										className="mt-0 flex-1 overflow-auto p-4"
									>
										<pre className="bg-muted/30 h-full min-h-[200px] overflow-auto rounded-md p-3 font-mono text-xs">
											{resendResponse.headers ||
												"No headers"}
										</pre>
									</TabsContent>
								</Tabs>
							) : (
								<div className="text-muted-foreground flex flex-1 flex-col items-center justify-center gap-3 p-8">
									<div className="rounded-full bg-gray-100 p-4 dark:bg-gray-800">
										<Send className="size-8 text-gray-400" />
									</div>
									<div className="text-center">
										<p className="font-medium">
											No response yet
										</p>
										<p className="mt-1 text-sm">
											Click Send to execute the request
										</p>
									</div>
								</div>
							)}
						</div>
					</div>

					{/* Footer */}
					<div className="flex items-center justify-between border-t bg-gray-50/50 px-6 py-3 dark:bg-gray-900/50">
						<p className="text-muted-foreground text-xs">
							Response will be decrypted automatically if
							encrypted
						</p>
						<Button
							variant="ghost"
							size="sm"
							onClick={() => setResendModalOpen(false)}
						>
							Close
						</Button>
					</div>
				</DialogContent>
			</Dialog>
		</div>
	);
}
