"use client";

import { useEffect, useState } from "react";
import { DependencySetupWizard } from "@/components/dependency-setup-wizard";
import { Spinner } from "@/components/ui/spinner";
import { useDependencies } from "@/hooks/useDependencies";
import { log } from "@/utils/logger";

interface DependencyWrapperProps {
	children: React.ReactNode;
	skipCheck?: boolean;
}

/**
 * Wrapper component that checks dependencies before rendering children
 * Shows setup wizard if dependencies are missing
 */
export function DependencyWrapper({ children, skipCheck = false }: DependencyWrapperProps) {
	const { checking, allAvailable } = useDependencies();
	const [setupComplete, setSetupComplete] = useState(false);
	const [hasChecked, setHasChecked] = useState(false);

	useEffect(() => {
		if (!checking && !hasChecked) {
			setHasChecked(true);
			if (allAvailable) {
				log.info("All dependencies available, proceeding to app", "Startup");
				setTimeout(() => {
					setSetupComplete(true);
				}, 5000);
			} else {
				log.info("Dependencies missing, showing setup wizard", "Startup");
			}
		}
	}, [checking, allAvailable, hasChecked]);

	// Skip check if requested (for development)
	if (skipCheck) {
		return <>{children}</>;
	}

	// Still checking
	if (checking) {
		return (
			<div className="bg-background flex min-h-screen items-center justify-center">
				<div className="space-y-4 text-center">
					<Spinner className="mx-auto h-12 w-12" />
					<div className="text-lg font-medium">Checking system dependencies...</div>
					<p className="text-muted-foreground text-sm">This will only take a moment</p>
				</div>
			</div>
		);
	}

	// Dependencies missing - show setup wizard
	if (!allAvailable && !setupComplete) {
		return (
			<div className="bg-background flex min-h-screen items-center justify-center p-4">
				<DependencySetupWizard autoSetup={true} onComplete={() => setSetupComplete(true)} />
			</div>
		);
	}

	// All good - render app
	return children;
}
