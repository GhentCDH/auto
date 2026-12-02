import type { InjectionKey, Ref } from 'vue';

/** What an image page shares with the links in it: its tags, and how to scroll to one. */
export interface ImagePage {
  tagIds: Ref<string[]>;
  scrollToTag: (tagId: string) => void;
}

export const imagePageKey: InjectionKey<ImagePage> = Symbol('imagePage');

export const tagAnchor = (tagId: string) => `tag-${tagId}`;
