# Build from the prepared website release folder, never the repository/secrets.
FROM node:24-bookworm-slim
WORKDIR /app
ENV NODE_ENV=production HOST=0.0.0.0 PORT=3000 NITRO_HOST=0.0.0.0 NITRO_PORT=3000
COPY --chown=node:node output/ .output/
COPY --chown=node:node tools/ tools/
USER node
EXPOSE 3000
CMD ["node", ".output/server/index.mjs"]
