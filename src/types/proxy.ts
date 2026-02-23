export interface ProxyConfig {
	port: number;
	host: string;
	enable_https: boolean;
}

export interface ProxyStatus {
	running: boolean;
	port: number;
	local_ip: string;
	cert_download_url: string;
}

export interface CapturedRequest {
	id: number;
	timestamp: number;
	method: string;
	url: string;
	host: string;
	path: string;
	status: number;
	request_headers: Record<string, string>;
	request_body: string | null;
	response_headers: Record<string, string>;
	response_body: string | null;
	content_type: string;
	duration: number;
	size: number;
}

export interface FilterOptions {
	search_query?: string;
	methods?: string[];
	status_codes?: number[];
	hosts?: string[];
	content_types?: string[];
	date_range?: {
		start: number;
		end: number;
	};
	limit?: number;
	offset?: number;
}

export interface ProxyStats {
	total: number;
	by_method: Record<string, number>;
}
