import * as nest from '@nestjs/common';

@nest.Controller('ping')
export class PingController {
  @nest.Get()
  ping(): string {
    return 'pong';
  }
}
