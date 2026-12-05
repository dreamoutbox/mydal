#!/bin/sh
set -eu

ENDPOINT="${AWS_ENDPOINT_URL:-http://rustfs:9000}"
BUCKET="${MYDAL_DEV_BUCKET:-mydal-dev}"
MAX_ATTEMPTS="${BUCKET_INIT_MAX_ATTEMPTS:-30}"
ATTEMPT=1

while [ "$ATTEMPT" -le "$MAX_ATTEMPTS" ]; do
    if aws --endpoint-url "$ENDPOINT" s3api head-bucket --bucket "$BUCKET" >/dev/null 2>&1; then
        echo "Bucket '$BUCKET' already exists."
        exit 0
    fi

    if aws --endpoint-url "$ENDPOINT" s3 mb "s3://$BUCKET" >/dev/null 2>&1; then
        echo "Created bucket '$BUCKET'."
        exit 0
    fi

    echo "Waiting for S3 endpoint at $ENDPOINT (attempt $ATTEMPT/$MAX_ATTEMPTS)..."
    ATTEMPT=$((ATTEMPT + 1))
    sleep 1
done

echo "Failed to ensure bucket '$BUCKET' after $MAX_ATTEMPTS attempts." >&2
exit 1
