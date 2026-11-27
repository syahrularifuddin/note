# ---- build stage: Bun only (no Node/npm anywhere) ----
FROM oven/bun:1-slim AS build
WORKDIR /src
COPY package.json bun.lock ./
RUN bun install --frozen-lockfile
COPY . .
RUN bun run build

# ---- runtime stage: Bun serves the static SPA, non-root ----
FROM oven/bun:1-slim
WORKDIR /app
ENV NODE_ENV=production PORT=3000
COPY --from=build /src/build ./build
COPY --from=build /src/server.js ./server.js
EXPOSE 3000
USER bun
CMD ["bun", "server.js"]
