import { Controller, Get } from '@nestjs/common';

// A controller only the tests mount; discovery leaves test files out.
@Controller('test-only')
class FakeController {
  @Get()
  ping() {}
}
