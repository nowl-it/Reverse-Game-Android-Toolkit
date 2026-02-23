// APP_PACKAGE_ID is now dynamic per game profile - use useGameStore().getActivePackageId()
// Legacy fallback for backward compatibility
export const DEFAULT_PACKAGE_ID = "com.awesomepiece.castle";

// Define keys for translated content
export const EDITOR_TAB_KEYS = {
	EXPLORER: "explorer",
	HEROES: "heroes",
};

export function getEditorTabs(t: (key: string) => string) {
	return [
		t(`editor.${EDITOR_TAB_KEYS.EXPLORER}.title`),
		t(`editor.${EDITOR_TAB_KEYS.HEROES}.title`),
	];
}
