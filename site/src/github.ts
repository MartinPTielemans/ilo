import numbers from "./github.json";

export const STARS: number = numbers.stars;

export const CONTRIBUTORS: { login: string; face?: string }[] = numbers.contributors;

export const FACES = "/media/contributors";

export const FACES_SHOWN = 6;
