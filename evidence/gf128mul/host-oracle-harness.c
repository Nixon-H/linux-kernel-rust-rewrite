#include <stdio.h>
#include <stdint.h>
#include <string.h>
#include <crypto/gf128mul.h>
static void ph(const char *name,const void *p){
 const unsigned char *c=p;printf("%s",name);for(int i=0;i<16;i++)printf("%02x",(unsigned int)c[i]);printf("\n");
}
static void mk(unsigned char *x,int seed){for(int i=0;i<16;i++)x[i]=(unsigned char)(seed+i*17+(i>>1)*3);}
int main(void){
 unsigned char a0[16],b0[16],zero[16]={0},onebe[16]={0},topbe[16]={0x80};
 onebe[15]=1;
 for(int seed=1;seed<=3;seed++){
  mk(a0,seed*17);mk(b0,seed*41+5);
  le128 x,y;memcpy(&x,a0,16);gf128mul_x8_ble(&y,&x);ph("x8_ble_in",a0);ph("x8_ble_out",&y);
  be128 ra,rb;memcpy(&ra,a0,16);memcpy(&rb,b0,16);gf128mul_lle(&ra,&rb);ph("lle_a",a0);ph("lle_b",b0);ph("lle_out",&ra);
  memcpy(&ra,a0,16);memcpy(&rb,b0,16);struct gf128mul_64k *t=gf128mul_init_64k_bbe(&rb);gf128mul_64k_bbe(&ra,t);ph("bbe_a",a0);ph("bbe_g",b0);ph("bbe_out",&ra);gf128mul_free_64k(t);
 }
 be128 rr,gg;memcpy(&rr,onebe,16);memcpy(&gg,onebe,16);struct gf128mul_64k *t=gf128mul_init_64k_bbe(&gg);gf128mul_64k_bbe(&rr,t);ph("bbe_one_a",onebe);ph("bbe_one_out",&rr);gf128mul_free_64k(t);
 memcpy(&rr,zero,16);memcpy(&gg,onebe,16);t=gf128mul_init_64k_bbe(&gg);gf128mul_64k_bbe(&rr,t);ph("bbe_zero_out",&rr);gf128mul_free_64k(t);
 memcpy(&rr,topbe,16);memcpy(&gg,topbe,16);t=gf128mul_init_64k_bbe(&gg);gf128mul_64k_bbe(&rr,t);ph("bbe_top_out",&rr);gf128mul_free_64k(t);
 return 0;
}
