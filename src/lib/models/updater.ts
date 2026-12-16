export interface ReleaseAssetInfo {
  name: string;
  downloadUrl: string;
  sizeBytes: number;
  sha256: string | null;
  assetKind: 'msi' | 'installer-exe' | 'portable-exe' | string;
}

export interface UpdateCheckResult {
  currentVersion: string;
  latestVersion: string;
  hasUpdate: boolean;
  releaseName: string;
  releaseNotes: string;
  publishedAt: string;
  htmlUrl: string;
  isPrerelease: boolean;
  asset: ReleaseAssetInfo | null;
  sha256VerifiedAvailable: boolean;
  installStrategy: 'msi-installer' | 'atomic-replace' | 'manual-browser' | string;
  checkedAt: string;
}

export interface UpdateApplyResult {
  status: 'restarting' | 'installer-launched' | 'up-to-date' | 'manual-required' | string;
  message: string;
  restartRequired: boolean;
  filePath: string | null;
  verifiedSha256: string | null;
}

export function formatBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes <= 0) return '0 B';
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}
