/** `docker.io/library/php:8.2` -> `php:8.2`, `docker.io/mathesar/x` -> `mathesar/x`:
 *  Docker Hub names as people write them. Other registries stay as they are. */
export function shortRef(ref: string): string {
  return ref.replace(/^docker\.io\/library\//, '').replace(/^docker\.io\//, '');
}

/** `ghcr.io/ghentcdh/app` -> `ghentcdh/app`, `docker.io/library/php` -> `php`: the name
 *  without its registry host, for places too narrow for the full reference. */
export function bareRef(ref: string): string {
  const short = shortRef(ref);
  const [first, ...rest] = short.split('/');
  const isHost = /[.:]/.test(first) || first === 'localhost';
  return isHost && rest.length > 0 ? rest.join('/') : short;
}

/** Whether an image belongs to one of `owners` (registry users or organizations):
 *  `ghentcdh` matches `ghcr.io/ghentcdh/app` and `docker.io/ghentcdh/app`. No owners
 *  matches every image. */
export function isOwnImage(ref: string, owners: string[]): boolean {
  if (owners.length === 0) return true;
  const namespace = ref.toLowerCase().split('/')[1];
  return namespace !== undefined && owners.includes(namespace);
}

/** The page of the application or service that runs an image. */
export function ownerPath(type: string, id: string): string {
  return `/${type === 'application' ? 'applications' : 'services'}/${id}`;
}

/** `sha256:d4cc60d8f4f2...` -> `d4cc60d8f4f2`. */
export function shortDigest(digest: string): string {
  return digest.replace('sha256:', '').slice(0, 12);
}

/** The registry's web page of a build, as close to the build as the registry allows:
 *  - Docker Hub: the page of the platform manifest (it shows that digest, not the index
 *    digest), or the tag when the platform digest is not known yet;
 *  - Quay: the manifest itself;
 *  - GHCR: the package (ghcr.io sends a browser to the GitHub page; it has no page per
 *    digest).
 *  Null for registries without a known web page. */
export function registryUrl(
  name: string,
  tag: string,
  build?: { digest: string; platform_digest: string | null } | null
): string | null {
  const [host, ...rest] = name.split('/');
  const path = rest.join('/');
  const q = encodeURIComponent(tag);
  switch (host) {
    case 'docker.io':
      if (build?.platform_digest) {
        const digest = build.platform_digest.replace(':', '-');
        return `https://hub.docker.com/layers/${path}/${q}/images/${digest}`;
      }
      return path.startsWith('library/')
        ? `https://hub.docker.com/_/${path.slice('library/'.length)}/tags?name=${q}`
        : `https://hub.docker.com/r/${path}/tags?name=${q}`;
    case 'ghcr.io':
      return `https://ghcr.io/${path}`;
    case 'quay.io':
      return build
        ? `https://quay.io/repository/${path}/manifest/${build.digest}`
        : `https://quay.io/repository/${path}?tab=tags`;
    default:
      return null;
  }
}
