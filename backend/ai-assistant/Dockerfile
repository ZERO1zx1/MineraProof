FROM python:3.12-slim
WORKDIR /app
COPY backend/ai-assistant/pyproject.toml ./
COPY backend/ai-assistant/app ./app
RUN --mount=type=secret,id=custom_ca,required=false \
    if [ -s /run/secrets/custom_ca ]; then \
      cat /etc/ssl/certs/ca-certificates.crt /run/secrets/custom_ca > /tmp/ca-bundle.crt; \
      export PIP_CERT=/tmp/ca-bundle.crt REQUESTS_CA_BUNDLE=/tmp/ca-bundle.crt; \
    fi && \
    python -m pip install --no-cache-dir --upgrade pip==26.3 && \
    python -m pip install --no-cache-dir . && chmod -R a+rX /app
USER 65532:65532
EXPOSE 8091
CMD ["uvicorn", "app.main:app", "--host", "0.0.0.0", "--port", "8091", "--no-server-header"]

